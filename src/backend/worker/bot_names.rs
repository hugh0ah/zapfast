//! Names of AI bots' chats.
//!
//! A chat with an AI bot (Meta AI, or an agent such as Muse) lives under an
//! `@bot` id, and its replies may carry no push name, so the list could only
//! call it "Unknown" (#1243). WhatsApp gives a bot's name in its profile,
//! read through USync's bot protocol. A bot saved in the phone's contacts
//! keeps its saved name instead: the address book outranks the profile.
//! Each bot chat still showing its bare id asks once a session; a failure
//! waits for the next connection.

use super::*;

impl Worker {
    /// Asks the bot profile for every bot chat that has no name yet.
    pub(super) fn ask_bot_names(&mut self) {
        let Ok(chats) = self.archive.chats() else {
            return;
        };
        let ids: Vec<String> = chats
            .into_iter()
            .filter(needs_bot_name)
            .map(|chat| chat.id)
            .collect();
        self.ask_bot_names_for(ids);
    }

    /// Asks the bot profile for these bot chats, those not asked this session.
    pub(super) fn ask_bot_names_for(&mut self, ids: Vec<String>) {
        if !matches!(self.status, LinkStatus::Connected) {
            return;
        }
        let Some(client) = self.client.clone() else {
            return;
        };
        let jids: Vec<Jid> = ids
            .into_iter()
            .filter(|id| crate::model::is_bot(id) && self.bot_names_asked.insert(id.clone()))
            .filter_map(|id| id.parse::<Jid>().ok())
            .collect();
        if jids.is_empty() {
            return;
        }
        let commands = self.commands.clone();
        let generation = self.privacy_generation;
        tokio::spawn(async move {
            use whatsapp_rust::usync::{
                UsyncContext, UsyncMode, UsyncOutcome, UsyncProtocol, UsyncProtocolKind,
                UsyncProtocolResult, UsyncQuery, UsyncUser,
            };
            let asked = jids.len();
            let asked_ids: Vec<String> = jids
                .iter()
                .map(|jid| jid.to_non_ad().to_string())
                .collect();
            let query = match UsyncQuery::new(
                UsyncMode::Query,
                UsyncContext::Interactive,
                vec![UsyncProtocol::BotProfileV1],
                jids.into_iter().map(UsyncUser::from_jid).collect(),
            ) {
                Ok(query) => query,
                Err(error) => {
                    log::warn!("could not ask for bot names: {error}");
                    return;
                }
            };
            let response = match client.query_usync(query).await {
                Ok(response) => response,
                Err(error) => {
                    log::warn!("could not read bot names: {error}");
                    let _ = commands.send(Command::BotNames {
                        generation,
                        names: Vec::new(),
                        failed: true,
                    });
                    return;
                }
            };
            let mut names: Vec<(String, String)> = response
                .users
                .iter()
                .filter_map(|user| {
                    let id = user.id.as_ref()?.to_non_ad().to_string();
                    match user.protocol(UsyncProtocolKind::Bot)? {
                        UsyncProtocolResult::Bot(UsyncOutcome::Value(profile)) => {
                            Some((id, profile.name.to_string()))
                        }
                        _ => None,
                    }
                })
                .collect();
            if names.len() < asked {
                // USync's bot protocol names third-party bots; first-party
                // assistants are named by the bot directory plus the profile
                // MEX operation WhatsApp Web uses. Counts only in the log.
                let named: std::collections::HashSet<&str> =
                    names.iter().map(|(id, _)| id.as_str()).collect();
                let missing: Vec<&str> = asked_ids
                    .iter()
                    .map(String::as_str)
                    .filter(|id| !named.contains(id))
                    .collect();
                match client.bots().list().await {
                    Ok(list) => {
                        let entries = list.flatten();
                        let mut profiles = 0usize;
                        for entry in &entries {
                            let id = entry.jid.to_non_ad().to_string();
                            if !missing.contains(&id.as_str()) {
                                continue;
                            }
                            if let Some(name) =
                                bot_profile_name(&client, &entry.persona_id).await
                            {
                                profiles += 1;
                                names.push((id, name));
                            } else if let Some(title) = &entry.card_title
                                && !title.trim().is_empty()
                            {
                                names.push((id, title.clone()));
                            }
                        }
                        log::info!(
                            "bot names: directory listed {} bots, {profiles} profiles named",
                            entries.len()
                        );
                    }
                    Err(error) => {
                        log::info!("bot names: directory unavailable: {error}");
                    }
                }
            }
            log::info!("bot names: {} of {asked} named", names.len());
            let _ = commands.send(Command::BotNames {
                generation,
                names,
                failed: false,
            });
        });
    }

    /// A bot's local alias, set by the reader in this client: the name
    /// they chose for the bot, kept in the archive's meta table so it is
    /// per account and survives restarts. It outranks the saved contact
    /// and the profile — it is the most recent explicit choice on this
    /// device.
    pub(super) fn bot_alias(&self, id: &str) -> Option<String> {
        let key = format!("bot_alias:{id}");
        self.archive
            .meta(&key)
            .ok()
            .flatten()
            .map(|alias| alias.trim().to_owned())
            .filter(|alias| !alias.is_empty())
    }

    /// Every stored bot alias, for the interface's name map.
    pub(super) fn bot_aliases(&self) -> Vec<(String, String)> {
        let Ok(rows) = self.archive.meta_prefixed("bot_alias:") else {
            return Vec::new();
        };
        rows.into_iter()
            .filter_map(|(key, value)| {
                let id = key.strip_prefix("bot_alias:")?.to_owned();
                let alias = value.trim().to_owned();
                (!alias.is_empty()).then_some((id, alias))
            })
            .collect()
    }

    /// Hands the stored bot aliases to the interface, with the chat list.
    pub(super) fn emit_bot_aliases(&self) {
        self.emit(Event::BotAliases(self.bot_aliases()));
    }

    /// Sets or clears a bot's local alias, renames the chat to it (or back
    /// to its best name when cleared), and tells the interface. The rename
    /// is direct: `refresh_chat_name` keeps a chat's stored name, so it
    /// would keep the old one instead of taking the alias.
    pub(super) fn set_bot_alias(&mut self, id: &str, alias: &str) {
        if !crate::model::is_bot(id) {
            return;
        }
        let alias = alias.trim();
        let key = format!("bot_alias:{id}");
        let stored = if alias.is_empty() {
            self.archive.delete_meta(&key)
        } else {
            self.archive.set_meta(&key, alias)
        };
        if let Err(error) = stored {
            log::warn!("could not store bot alias: {error}");
            return;
        }
        let name = self.chat_name(id, None);
        if let Ok(Some(chat)) = self.archive.chat(id)
            && chat.name != name
        {
            let _ = self.archive.rename_chat(id, &name);
        }
        self.emit_chat(id);
        self.emit_bot_aliases();
    }

    /// Files the names the bot profiles gave. A failed query is asked again
    /// on the next connection. A bot saved in the phone's contacts keeps its
    /// saved name: the address book outranks the profile, so a profile
    /// saying "Muse" never renames a bot saved as "Jarvis". A local alias
    /// outranks both.
    pub(super) fn bot_names(
        &mut self,
        generation: u64,
        names: Vec<(String, String)>,
        failed: bool,
    ) {
        if generation != self.privacy_generation {
            return;
        }
        if failed {
            self.bot_names_asked.clear();
            return;
        }
        let mut kept = 0usize;
        for (id, name) in names {
            let name = name.trim();
            if name.is_empty() || !crate::model::is_bot(&id) {
                continue;
            }
            if self.bot_alias(&id).is_some() {
                continue;
            }
            if self.contact_full_name(&id).is_some() {
                kept += 1;
                continue;
            }
            let Ok(Some(chat)) = self.archive.chat(&id) else {
                continue;
            };
            if chat.name != name && self.archive.rename_chat(&id, name).is_ok() {
                self.emit_chat(&id);
            }
        }
        if kept > 0 {
            log::info!("bot names: {kept} kept their saved contact name over the profile name");
        }
    }
}

/// One bot's display name from the profile MEX operation, by persona id.
async fn bot_profile_name(client: &Client, persona_id: &str) -> Option<String> {
    use whatsapp_rust::mex_operation;
    use whatsapp_rust::wacore::iq::mex_operations::fetch_bot_profiles_gql;
    let mut variables = fetch_bot_profiles_gql::Variables::default();
    variables.ids = Some(persona_id.to_owned());
    let request = mex_operation!(fetch_bot_profiles_gql).request(variables);
    let response = client.mex().execute(request).await.ok()?;
    let data = response.data?;
    let parsed: fetch_bot_profiles_gql::Response = serde_json::from_value(data).ok()?;
    parsed
        .xfb_fetch_genai_personas?
        .into_iter()
        .find_map(|persona| {
            persona
                .latest_published_version_for_viewer
                .and_then(|version| version.name)
        })
        .filter(|name| !name.trim().is_empty())
}

/// Whether a chat is a bot's still showing no name from its profile: none,
/// its bare id, or a push name (`~Name`).
pub(super) fn needs_bot_name(chat: &Chat) -> bool {
    crate::model::is_bot(&chat.id)
        && (chat.name.trim().is_empty()
            || chat.name == fallback_name(&chat.id)
            || chat.name.starts_with('~'))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bot chat filed under its bare id is asked for its name; once the
    /// profile names it, the name sticks, and a push name or a contact
    /// refresh cannot turn it back into the id (#1243).
    #[tokio::test]
    async fn a_bot_chat_takes_its_profile_name_and_keeps_it() {
        let (mut worker, _events, _inbox, _wa) = super::super::receipt_tests::worker();
        let bot = "1807000000000001@bot";
        worker.ensure_chat(bot, None);
        let chat = worker.archive.chat(bot).unwrap().unwrap();
        assert!(needs_bot_name(&chat), "{chat:?}");
        let generation = worker.privacy_generation;
        worker.bot_names(
            generation,
            vec![(bot.to_owned(), " Fixture AI ".to_owned())],
            false,
        );
        let chat = worker.archive.chat(bot).unwrap().unwrap();
        assert_eq!(chat.name, "Fixture AI");
        assert!(!needs_bot_name(&chat));
        worker.refresh_chat_name(bot);
        worker.ensure_chat(bot, Some("Pushed"));
                    assert_eq!(worker.archive.chat(bot).unwrap().unwrap().name, "Fixture AI");

        // A person's chat is never renamed from a bot answer, nor a name
        // from an earlier link applied.
        let person = "4917000000002@s.whatsapp.net";
        worker.ensure_chat(person, None);
        worker.bot_names(
            generation,
            vec![(person.to_owned(), "Bot".to_owned())],
            false,
        );
        worker.bot_names(
            generation + 1,
            vec![(bot.to_owned(), "Other".to_owned())],
            false,
        );
        assert_ne!(worker.archive.chat(person).unwrap().unwrap().name, "Bot");
                    assert_eq!(worker.archive.chat(bot).unwrap().unwrap().name, "Fixture AI");
    }

    /// A local alias outranks the saved contact and the profile: the bot
    /// keeps it when the contact arrives, when the profile answers, and
    /// when a push name arrives with a message.
    #[tokio::test]
    async fn a_local_alias_beats_the_saved_contact_and_the_profile() {
        let (mut worker, _events, _inbox, _wa) = super::super::receipt_tests::worker();
        let bot = "1807000000000001@bot";
        worker.ensure_chat(bot, Some("Meta AI"));
        let generation = worker.privacy_generation;
        worker.set_bot_alias(bot, "  Jarvis  ");
        assert_eq!(worker.bot_alias(bot).as_deref(), Some("Jarvis"));
        assert_eq!(worker.archive.chat(bot).unwrap().unwrap().name, "Jarvis");
        assert_eq!(
            worker.bot_aliases(),
            vec![(bot.to_owned(), "Jarvis".to_owned())]
        );
        // The phone then syncs the saved contact: the alias still wins.
        worker.contacts.insert(
            bot.to_owned(),
            crate::model::Contact {
                id: bot.to_owned(),
                full_name: Some("Jarvis".to_owned()),
                first_name: None,
                push_name: Some("Meta AI".to_owned()),
            },
        );
        worker.refresh_chat_name(bot);
                    assert_eq!(worker.archive.chat(bot).unwrap().unwrap().name, "Jarvis");
        // A later profile answer must not rename it.
        worker.bot_names(
            generation,
            vec![(bot.to_owned(), "Muse".to_owned())],
            false,
        );
                    assert_eq!(worker.archive.chat(bot).unwrap().unwrap().name, "Jarvis");
        // Nor does a push name arriving with a message.
        worker.ensure_chat(bot, Some("Meta AI"));
                    assert_eq!(worker.archive.chat(bot).unwrap().unwrap().name, "Jarvis");
    }

    /// Clearing the alias hands the name back to the saved contact, and
    /// an empty alias is stored as no alias at all.
    #[tokio::test]
    async fn clearing_the_alias_hands_the_name_back_to_the_contact() {
        let (mut worker, _events, _inbox, _wa) = super::super::receipt_tests::worker();
        let bot = "1807000000000001@bot";
        worker.ensure_chat(bot, Some("Meta AI"));
        worker.contacts.insert(
            bot.to_owned(),
            crate::model::Contact {
                id: bot.to_owned(),
                full_name: Some("Jarvis".to_owned()),
                first_name: None,
                push_name: Some("Meta AI".to_owned()),
            },
        );
        worker.refresh_chat_name(bot);
                    assert_eq!(worker.archive.chat(bot).unwrap().unwrap().name, "Jarvis");
        worker.set_bot_alias(bot, "Muse");
                    assert_eq!(worker.archive.chat(bot).unwrap().unwrap().name, "Muse");
        worker.set_bot_alias(bot, "   ");
        assert_eq!(worker.bot_alias(bot), None);
        assert!(worker.bot_aliases().is_empty());
                    assert_eq!(worker.archive.chat(bot).unwrap().unwrap().name, "Jarvis");
    }

    /// Only a bot takes an alias: a person's chat is untouched.
    #[tokio::test]
    async fn a_persons_chat_cannot_take_a_bot_alias() {
        let (mut worker, _events, _inbox, _wa) = super::super::receipt_tests::worker();
        let person = "4917000000002@s.whatsapp.net";
        worker.ensure_chat(person, Some("Ada"));
        worker.set_bot_alias(person, "Not A Bot");
        assert_eq!(worker.bot_alias(person), None);
                    assert_eq!(worker.archive.chat(person).unwrap().unwrap().name, "~Ada");
    }

    /// A failed query forgets what it asked, so the next connection asks again.
    #[tokio::test]
    async fn a_failed_bot_name_query_is_asked_again() {
        let (mut worker, _events, _inbox, _wa) = super::super::receipt_tests::worker();
        worker.bot_names_asked.insert("1@bot".to_owned());
        worker.bot_names(worker.privacy_generation, Vec::new(), true);
        assert!(worker.bot_names_asked.is_empty());
    }

    /// A bot saved in the phone's contacts as "Jarvis" keeps that name: the
    /// profile name "Muse" never overwrites it, a contact arriving after
    /// the profile renames the chat to the saved name, and a push name
    /// arriving with a message does not turn it back.
    #[tokio::test]
    async fn a_saved_contact_name_beats_the_bot_profile_name() {
        let (mut worker, _events, _inbox, _wa) = super::super::receipt_tests::worker();
        let bot = "1807000000000001@bot";
        worker.ensure_chat(bot, Some("Meta AI"));
                    assert_eq!(worker.archive.chat(bot).unwrap().unwrap().name, "~Meta AI");
        // The profile names it Muse while no contact is saved.
        let generation = worker.privacy_generation;
        worker.bot_names(
            generation,
            vec![(bot.to_owned(), "Muse".to_owned())],
            false,
        );
        assert_eq!(worker.archive.chat(bot).unwrap().unwrap().name, "Muse");
        // The phone then syncs the saved contact: the chat takes Jarvis.
        worker.contacts.insert(
            bot.to_owned(),
            crate::model::Contact {
                id: bot.to_owned(),
                full_name: Some("Jarvis".to_owned()),
                first_name: None,
                push_name: Some("Meta AI".to_owned()),
            },
        );
        worker.refresh_chat_name(bot);
                    assert_eq!(worker.archive.chat(bot).unwrap().unwrap().name, "Jarvis");
        // A later profile answer must not rename it back.
        worker.bot_names(
            generation,
            vec![(bot.to_owned(), "Muse".to_owned())],
            false,
        );
                    assert_eq!(worker.archive.chat(bot).unwrap().unwrap().name, "Jarvis");
        // Nor does a push name arriving with a message.
        worker.ensure_chat(bot, Some("Meta AI"));
                    assert_eq!(worker.archive.chat(bot).unwrap().unwrap().name, "Jarvis");
    }
}
