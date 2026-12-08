//! Meta AI messages.
//!
//! A message that invokes Meta AI arrives wrapped in `bot_invoke_message`, and
//! Meta AI answers with a `rich_response_message`: a list of parts, each text,
//! code, a table, a formula, an image, or a map. The parts that are text at
//! heart become one text message, code in a WhatsApp monospace block; a reply
//! with none of them shows as an unsupported message rather than vanishing.
//!
//! Current replies often carry no parts at all: their words live only in the
//! unified body (`unified_response.data`, JSON with `sections`, each section's
//! `view_model.primitive.text` holding markdown). That layout is read as the
//! fallback when the parts are empty, so a plain-text answer renders instead
//! of the placeholder.
//!
//! Agents such as Muse wrap their messages in `bot_task_message` and
//! `bot_forwarded_message` instead. Those wrappers carry an ordinary message
//! inside, so they are unwrapped the same way; internal traffic inside one
//! still classifies as nothing.

use super::*;
use whatsapp_rust::waproto::whatsapp::AIRichResponseMessage;
use whatsapp_rust::waproto::whatsapp::AIRichResponseSubMessage;
#[cfg(test)]
use whatsapp_rust::waproto::whatsapp::AIRichResponseUnifiedResponse;

/// What an unreadable reply is called in its placeholder.
const UNREADABLE: &str = "Meta AI reply";

/// The message inside a Meta AI invocation, unwrapped like the library's own
/// wrappers.
pub(super) fn invoked(base: &wa::Message) -> Option<&wa::Message> {
    base.bot_invoke_message
        .as_option()
        .and_then(|wrapper| wrapper.message.as_option())
        .map(|inner| inner.get_base_message())
}

/// The message inside a bot task, unwrapped the same way.
pub(super) fn task(base: &wa::Message) -> Option<&wa::Message> {
    base.bot_task_message
        .as_option()
        .and_then(|wrapper| wrapper.message.as_option())
        .map(|inner| inner.get_base_message())
}

/// The message inside a forwarded bot message, unwrapped the same way.
pub(super) fn forwarded(base: &wa::Message) -> Option<&wa::Message> {
    base.bot_forwarded_message
        .as_option()
        .and_then(|wrapper| wrapper.message.as_option())
        .map(|inner| inner.get_base_message())
}

/// The message inside any bot wrapper: an invocation, a task, or a forward.
pub(super) fn wrapped(base: &wa::Message) -> Option<&wa::Message> {
    invoked(base)
        .or_else(|| task(base))
        .or_else(|| forwarded(base))
}

/// A rich response as the text it reads as.
pub(super) fn content(reply: &AIRichResponseMessage) -> Content {
    let mut parts: Vec<String> = reply.submessages.iter().filter_map(part).collect();
    if parts.is_empty() {
        parts = unified_texts(reply);
    }
    if parts.is_empty() {
        // Shape only: never log the reply itself.
        log::debug!(
            "rich reply unreadable: submessages={} types={:?} unified={} unified_len={} recipient_meta={}",
            reply.submessages.len(),
            reply
                .submessages
                .iter()
                .map(|part| part.message_type)
                .collect::<Vec<_>>(),
            reply.unified_response.as_option().is_some(),
            reply
                .unified_response
                .as_option()
                .and_then(|unified| unified.data.as_ref())
                .map(|data| data.len())
                .unwrap_or(0),
            reply.original_recipient_metadata.as_option().is_some(),
        );
        return Content::Unsupported {
            what: UNREADABLE.to_owned(),
        };
    }
    Content::Text {
        text: parts.join("\n\n"),
        preview: None,
    }
}

/// Text from a rich response's unified body. Each section's
/// `view_model.primitive.text` holds markdown; the body is JSON, sometimes
/// base64-encoded. The original-recipient copy is tried only when the main
/// body yields nothing.
fn unified_texts(reply: &AIRichResponseMessage) -> Vec<String> {
    for unified in [
        reply.unified_response.as_option(),
        reply.original_recipient_metadata.as_option(),
    ]
    .into_iter()
    .flatten()
    {
        let Some(data) = unified.data.as_deref() else {
            continue;
        };
        let texts = unified_json_texts(data);
        if !texts.is_empty() {
            return texts;
        }
    }
    Vec::new()
}

fn unified_json_texts(data: &[u8]) -> Vec<String> {
    let value: serde_json::Value = match serde_json::from_slice(data) {
        Ok(value) => value,
        Err(_) => {
            use base64::Engine;
            let decoded = match base64::engine::general_purpose::STANDARD.decode(data) {
                Ok(decoded) => decoded,
                Err(_) => return Vec::new(),
            };
            match serde_json::from_slice(&decoded) {
                Ok(value) => value,
                Err(_) => return Vec::new(),
            }
        }
    };
    let mut texts = Vec::new();
    if let Some(sections) = value
        .get("sections")
        .and_then(|sections| sections.as_array())
    {
        for section in sections {
            let text = section
                .get("view_model")
                .and_then(|model| model.get("primitive"))
                .and_then(|primitive| primitive.get("text"))
                .and_then(|text| text.as_str());
            if let Some(text) = text.map(str::trim).filter(|text| !text.is_empty()) {
                texts.push(text.to_owned());
            }
        }
    }
    texts
}

fn part(part: &AIRichResponseSubMessage) -> Option<String> {
    let mut pieces = Vec::new();
    if let Some(text) = part
        .message_text
        .as_deref()
        .filter(|text| !text.trim().is_empty())
    {
        pieces.push(text.trim_end().to_owned());
    }
    if let Some(code) = part.code_metadata.as_option() {
        let body: String = code
            .code_blocks
            .iter()
            .filter_map(|block| block.code_content.as_deref())
            .collect();
        let body = body.trim_matches('\n');
        if !body.trim().is_empty() {
            pieces.push(format!("```\n{body}\n```"));
        }
    }
    if let Some(table) = part.table_metadata.as_option() {
        let rows = table
            .title
            .iter()
            .filter(|title| !title.trim().is_empty())
            .cloned()
            .chain(
                table
                    .rows
                    .iter()
                    .filter(|row| !row.items.is_empty())
                    .map(|row| row.items.join(" | ")),
            )
            .collect::<Vec<_>>();
        if !rows.is_empty() {
            pieces.push(rows.join("\n"));
        }
    }
    if let Some(text) = part
        .latex_metadata
        .as_option()
        .and_then(|latex| latex.text.as_deref())
        .filter(|text| !text.trim().is_empty())
    {
        pieces.push(text.trim_end().to_owned());
    }
    if let Some(text) = part
        .image_metadata
        .as_option()
        .and_then(|image| image.image_text.as_deref())
        .filter(|text| !text.trim().is_empty())
    {
        pieces.push(text.trim_end().to_owned());
    }
    (!pieces.is_empty()).then(|| pieces.join("\n\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use whatsapp_rust::waproto::whatsapp::{
        AIRichResponseCodeMetadata, AIRichResponseMapMetadata, AIRichResponseTableMetadata,
        ai_rich_response_code_metadata::AIRichResponseCodeBlock,
        ai_rich_response_table_metadata::AIRichResponseTableRow,
    };

    fn text(text: &str) -> AIRichResponseSubMessage {
        {
            let mut proto = AIRichResponseSubMessage::default();
            proto.message_text = Some(text.into());
            proto
        }
    }

    fn reply(parts: Vec<AIRichResponseSubMessage>) -> wa::Message {
        {
            let mut proto = wa::Message::default();
            proto.rich_response_message = MessageField::some({
                let mut proto = AIRichResponseMessage::default();
                proto.submessages = parts;
                proto
            });
            // Bot replies carry their bot metadata here.
            proto.message_context_info = MessageField::some(wa::MessageContextInfo::default());
            proto
        }
    }

    #[test]
    fn a_rich_reply_reads_as_one_text_message() {
        let code = {
            let mut proto = AIRichResponseSubMessage::default();
            proto.code_metadata = MessageField::some({
                let mut proto = AIRichResponseCodeMetadata::default();
                proto.code_language = Some("rust".into());
                proto.code_blocks = ["fn main() ", "{}", "\n"]
                    .into_iter()
                    .map(|piece| {
                        let mut proto = AIRichResponseCodeBlock::default();
                        proto.code_content = Some(piece.into());
                        proto
                    })
                    .collect();
                proto
            });
            proto
        };
        let table = {
            let mut proto = AIRichResponseSubMessage::default();
            proto.table_metadata = MessageField::some({
                let mut proto = AIRichResponseTableMetadata::default();
                proto.title = Some("Planets".into());
                proto.rows = vec![
                    {
                        let mut proto = AIRichResponseTableRow::default();
                        proto.items = vec!["Name".into(), "Moons".into()];
                        proto.is_heading = Some(true);
                        proto
                    },
                    {
                        let mut proto = AIRichResponseTableRow::default();
                        proto.items = vec!["Mars".into(), "2".into()];
                        proto.is_heading = None;
                        proto
                    },
                ];
                proto
            });
            proto
        };
        let map = {
            let mut proto = AIRichResponseSubMessage::default();
            proto.map_metadata = MessageField::some(AIRichResponseMapMetadata::default());
            proto
        };
        let message = reply(vec![text("Here you go:\n"), code, table, map]);
        assert_eq!(
            classify(&message),
            Some(Content::text(
                "Here you go:\n\n```\nfn main() {}\n```\n\nPlanets\nName | Moons\nMars | 2"
            ))
        );
    }

    fn unified(body: &str) -> AIRichResponseUnifiedResponse {
        let mut proto = AIRichResponseUnifiedResponse::default();
        proto.data = Some(body.as_bytes().to_vec());
        proto
    }

    fn with_rich(rich: AIRichResponseMessage) -> wa::Message {
        {
            let mut proto = wa::Message::default();
            proto.rich_response_message = MessageField::some(rich);
            // Bot replies carry their bot metadata here.
            proto.message_context_info = MessageField::some(wa::MessageContextInfo::default());
            proto
        }
    }

    #[test]
    fn a_unified_only_reply_reads_its_sections_as_text() {
        let mut rich = AIRichResponseMessage::default();
        rich.unified_response = MessageField::some(unified(
            r#"{"response_id":"r1","sections":[{"view_model":{"primitive":{"text":"Hello **there**"}}},{"view_model":{"primitive":{"text":"Second block"}}}]}"#,
        ));
        assert_eq!(
            classify(&with_rich(rich)),
            Some(Content::text("Hello **there**\n\nSecond block"))
        );
    }

    /// A unified-only bot reply keeps accents as UTF-8.
    ///
    /// Same round-8 report as `outgoing_text_keeps_accents_as_utf8`:
    /// the bot chat is where the mojibake was seen, so the reply side
    /// is pinned too. The unified body is JSON, parsed strict UTF-8
    /// by serde_json, and the section text reaches the bubble unchanged.
    #[test]
    fn a_unified_reply_keeps_accents_as_utf8() {
        let mut rich = AIRichResponseMessage::default();
        rich.unified_response = MessageField::some(unified(
            r#"{"response_id":"r4","sections":[{"view_model":{"primitive":{"text":"Probando la conexión: niño, pingüino"}}}]}"#,
        ));
        assert_eq!(
            classify(&with_rich(rich)),
            Some(Content::text("Probando la conexión: niño, pingüino"))
        );
    }

    #[test]
    fn a_base64_unified_reply_reads_as_text() {
        use base64::Engine;
        let json = r#"{"response_id":"r2","sections":[{"view_model":{"primitive":{"text":"Encoded answer"}}}]}"#;
        let encoded = base64::engine::general_purpose::STANDARD.encode(json);
        let mut rich = AIRichResponseMessage::default();
        rich.unified_response = MessageField::some(unified(&encoded));
        assert_eq!(
            classify(&with_rich(rich)),
            Some(Content::text("Encoded answer"))
        );
    }

    #[test]
    fn a_unified_reply_without_text_is_a_placeholder() {
        let mut rich = AIRichResponseMessage::default();
        rich.unified_response =
            MessageField::some(unified(r#"{"response_id":"r3","sections":[]}"#));
        assert_eq!(
            classify(&with_rich(rich)),
            Some(Content::Unsupported {
                what: UNREADABLE.into()
            })
        );
    }

    #[test]
    fn submessage_parts_win_over_the_unified_body() {
        let mut rich = AIRichResponseMessage::default();
        rich.submessages = vec![text("Plain part")];
        rich.unified_response = MessageField::some(unified(
            r#"{"sections":[{"view_model":{"primitive":{"text":"Unified part"}}}]}"#,
        ));
        assert_eq!(
            classify(&with_rich(rich)),
            Some(Content::text("Plain part"))
        );
    }

    #[test]
    fn a_reply_without_readable_parts_is_a_placeholder() {
        let map = {
            let mut proto = AIRichResponseSubMessage::default();
            proto.map_metadata = MessageField::some(AIRichResponseMapMetadata::default());
            proto
        };
        for message in [reply(Vec::new()), reply(vec![map, text("  ")])] {
            assert_eq!(
                classify(&message),
                Some(Content::Unsupported {
                    what: UNREADABLE.into()
                })
            );
        }
    }

    #[test]
    fn a_reply_keeps_its_quote() {
        let message = {
            let mut proto = wa::Message::default();
            proto.rich_response_message = MessageField::some({
                let mut proto = AIRichResponseMessage::default();
                proto.submessages = vec![text("Answer")];
                proto.context_info = MessageField::some({
                    let mut proto = wa::ContextInfo::default();
                    proto.stanza_id = Some("question".into());
                    proto
                });
                proto
            });
            proto
        };
        assert_eq!(
            context_of(&message).and_then(|context| context.stanza_id.as_deref()),
            Some("question")
        );
    }

    #[test]
    fn an_invocation_shows_the_message_inside_it() {
        let invocation = {
            let mut proto = wa::Message::default();
            proto.bot_invoke_message = MessageField::some({
                let mut proto = wa::message::FutureProofMessage::default();
                proto.message = MessageField::some({
                    let mut proto = wa::Message::default();
                    proto.extended_text_message = MessageField::some({
                        let mut proto = wa::message::ExtendedTextMessage::default();
                        proto.text = Some("@Meta AI what is a moth?".into());
                        proto.context_info = MessageField::some({
                            let mut proto = wa::ContextInfo::default();
                            proto.mentioned_jid = vec!["fixture@bot".into()];
                            proto
                        });
                        proto
                    });
                    proto
                });
                proto
            });
            proto.message_context_info = MessageField::some(wa::MessageContextInfo::default());
            proto
        };
        assert_eq!(
            classify(&invocation),
            Some(Content::text("@Meta AI what is a moth?"))
        );
        assert_eq!(mentioned_of(&invocation), ["fixture@bot"]);
    }

    #[test]
    fn a_task_and_a_forward_show_the_message_inside_them() {
        let text_inside = |body: &str| {
            let mut proto = wa::Message::default();
            proto.extended_text_message = MessageField::some({
                let mut proto = wa::message::ExtendedTextMessage::default();
                proto.text = Some(body.into());
                proto
            });
            proto
        };
        let wrap = |inner: wa::Message| {
            let mut wrapper = wa::message::FutureProofMessage::default();
            wrapper.message = MessageField::some(inner);
            wrapper
        };
        let task = {
            let mut proto = wa::Message::default();
            proto.bot_task_message =
                MessageField::some(wrap(text_inside("Done: the report is ready")));
            proto
        };
        assert_eq!(
            classify(&task),
            Some(Content::text("Done: the report is ready"))
        );
        let forwarded = {
            let mut proto = wa::Message::default();
            proto.bot_forwarded_message = MessageField::some(wrap(text_inside("Forwarded answer")));
            proto
        };
        assert_eq!(
            classify(&forwarded),
            Some(Content::text("Forwarded answer"))
        );
        // Internal traffic inside a task wrapper stays internal.
        let bundle = {
            let mut proto = wa::Message::default();
            proto.bot_task_message = MessageField::some(wrap({
                let mut proto = wa::Message::default();
                proto.message_history_bundle = MessageField::some(Default::default());
                proto
            }));
            proto
        };
        assert_eq!(classify(&bundle), None);
    }

    #[test]
    fn unknown_content_with_context_info_is_a_placeholder_and_metadata_alone_is_not() {
        let unknown = {
            let mut proto = wa::Message::default();
            proto.music_message = MessageField::some({
                let mut proto = wa::message::MusicMessage::default();
                proto.song_uri = Some("https://example.invalid/song".into());
                proto
            });
            proto.message_context_info = MessageField::some(wa::MessageContextInfo::default());
            proto
        };
        assert!(matches!(
            classify(&unknown),
            Some(Content::Unsupported { .. })
        ));
        let metadata = {
            let mut proto = wa::Message::default();
            proto.message_context_info = MessageField::some(wa::MessageContextInfo::default());
            proto
        };
        assert_eq!(classify(&metadata), None);
        let key_share = {
            let mut proto = wa::Message::default();
            proto.sender_key_distribution_message = MessageField::some(Default::default());
            proto.message_context_info = MessageField::some(wa::MessageContextInfo::default());
            proto
        };
        assert_eq!(classify(&key_share), None);
    }
}
