# Round 8, point 1 — bot name, photo and Muse menu: status

Worktree: `~/workspace/zapfast-parallel/round8/name/zapfast`,
branch `muse-round8-name`, base `3c5b343` (main: round 7 merged).
Do NOT push; integration is coordinated by the parent agent.

Ported from `zapfast-parallel/bot-ui` commit `2c254ee` (worktree
`~/workspace/zapfast-parallel/full/zapfast-ui`, base `f2d6c1e`): only
the pieces this point owns — the call buttons hidden in bot chats,
the Web info-panel rows as outbound links, and the mobile app's Muse
menu opened from the bot's photo. NOT ported: rich bot replies, incoming
link previews, fuller Markdown, typing from AI metadata ops — those
belong to other round-8 points (or are already in round 7's merge).

## What changed here

- **Name priority** (`src/backend/worker.rs`, `src/backend/worker/bot_names.rs`):
  the name saved with the contact now outranks every protocol-given
  name for a bot chat. `bot_names()` no longer renames a bot that has a
  saved contact name, and `keeps_its_name()` no longer shields a bot's
  profile name from a contact rename — so a bot saved as "Jarvis" stays
  Jarvis when its profile says "Muse" and its messages carry push name
  "Meta AI". Order for a bot chat is now: saved contact name, bot
  profile name (MEX/USync), push name with `~`, bare id. The UI
  (`App::person_name_of`) already preferred the saved contact name, so
  the header and the list follow the stored name once the contact sync
  delivers it. Test: `a_saved_contact_name_beats_the_bot_profile_name`.
- **Avatar** (`src/backend/worker.rs`, `fetch_avatar_try`): a bot's
  picture query now carries its persona id (bot id plus `"$1"`), which
  the profile-picture IQ accepts for Meta AI bots; without it the
  server may answer nothing and the chat keeps its `MA` initials. A
  failed or empty picture answer for a bot is now a `warn` in the log,
  not a silent debug line. No avatar is invented when the download
  fails.
- **Header and menu** (`src/ui/conversation.rs`, `src/ui/info.rs`,
  `src/model.rs`, `src/theme.rs`, `assets/icons/`): call and video-call
  buttons are hidden in `@bot` chats (`callable`, `call_menu`); tapping
  the bot's photo in the header opens `InfoView::BotMenu` — Ideas,
  Library, Connectors, Activity, divider, New space with the app's own
  description, photo + name at the bottom — while the name beside it
  still opens the contact info. The info panel keeps Web's real rows
  (Activity, Approval history, Scheduled tasks, Muse subscription) as
  outbound links to `https://muse.ai`, each marked "Only on the Muse
  website". No Connectors or Spaces row was invented in the Web panel:
  those sections do not exist there. Four new Lucide-style icons
  (`circle-plus`, `layout-grid`, `lightbulb`, `shapes`).
- **Docs**: `docs/bot-functions-mapping.md` (ported unchanged: the
  per-section evidence for what is and is not replicable) and this file.

## Variant 2 (`feat/variant-2-mediaretry-hybrid`)

- **Native menu pages** (`src/ui/info.rs`, `src/model.rs`): every
  row now opens a page rendered inside zapfast
  (`InfoView::BotSection`), and the outbound links to
  `https://muse.ai` are gone (`MUSE_SITE` and `web_row` removed).
  Activity shows real local data (link state, live typing or
  recording, the chat's last 10 messages with time, sender and first
  line); every other section renders an honest "not available in
  ZapFast" page. The menu gains a Rename row (the saved name is the
  header's name) and a Workspaces row.
- **Name** (`src/app.rs`): the header never shows a bot's push name.
  `person_name_of` skips push names for bots and tilde-prefixed chat
  names, so the order is saved contact name, profile name,
  "AI assistant" — never "~Meta AI". Test:
  `a_bot_is_never_shown_as_tilde_meta_ai`.
- **Docs**: `docs/bot-functions-mapping.md` updated (per-section
  "Native page" notes, Workspaces section, variant-2 tail).

## What is NOT verified

- No live verification: the name "Jarvis", the real avatar and the
  menu can only be confirmed after installing on the tower and opening
  the bot chat — the contact sync has to deliver the saved "Jarvis"
  contact for the `@bot` JID, and the picture IQ has to answer with the
  persona id. If the phone never syncs a contact for the bot JID, the
  header falls back to the profile name "Muse", not "Jarvis".
- The native menu pages were not rendered live in this worktree (no
  install, no captures, per the mission rules); Hugo tests them on
  the laptop.
- Verified-badge checkmark next to "Muse" is not drawn: zapfast has
  no verified-badge concept anywhere in its UI.
- Ideas / Library / Connectors view contents were never verified (no
  more captures coming, per Hugo 2026-12-08 11:45 CET) — see the mapping
  doc for what is deduction vs evidence.

## References

- Prior work: `~/workspace/zapfast-parallel/full/zapfast-ui/docs/bot-ui-status.md`
- Real references: `~/workspace/your_files/muse-web-chat-1.png`,
  `muse-web-panel-1.png`, `muse-web-actividad-1.png` (WhatsApp Web,
  11:40 CET); `workspace/user/media_library/image/
  Screenshot_20261208_114417.jpg` (mobile app menu, 11:44 CET)
