# Muse bot chat: what each function does, and what zapfast can replicate

Reference material, in order of authority:

- **Mobile app menu** — Hugo's capture, 2026-12-08 11:44 CET
  (`workspace/user/media_library/image/Screenshot_20261208_114417.jpg`):
  tapping Muse's photo opens a dark panel sliding from the right with,
  in order: Ideas, Biblioteca, Conectores, Actividad, a divider,
  "Nuevo espacio" plus its description, and Muse's photo + "Muse" at
  the bottom. This is the target menu for zapfast. No animation or CSS
  is visible in the capture; none is invented.
- **WhatsApp Web panel** — inspection 2026-12-08 11:40 CET (session
  linked by Hugo; DevTools could not be opened, so no CSS/keyframes):
  the "Info. del contacto" panel lists Actividad, Historial de
  aprobaciones, Tareas programadas, Suscripción a Muse (Plan gratuito,
  1 % utilizado), then the generic WhatsApp rows. This is a reduced
  version of the mobile menu, not a second menu.
- **Protocol / session evidence** — `whatsapp-rust` in this worktree's
  parent checkout (`../whatsapp-rust`), the bot diagnosis in
  `~/workspace/zapfast-parallel/bot-parity-diagnosis.md`, and the live
  bot chat (`1807055946647697@bot`, bidirectional since 2026-12-08).

Rule for this document: a section is "replicable" only when its data
arrives through the WhatsApp companion protocol or a public endpoint
zapfast can already reach. Everything else is marked server-side.
Variant 2 (`feat/variant-2-mediaretry-hybrid`) renders every menu
page natively inside zapfast (`InfoView::BotSection`): Activity is
backed by this client's own data, and every other section renders an
honest "not available in ZapFast" page. No row opens a browser or
links to the Muse website; no page URL is invented. The earlier
outbound-link bridge (`https://muse.ai`) is gone in this variant.

## Mobile menu sections

### Ideas

- **What it does in the app:** a list of suggested ideas/prompts to
  try with Muse (the app's Ideas tab). The capture shows only the row
  and its bulb icon; the contents of the Ideas view were **not
  verified** — no further captures are coming (Hugo, 11:45 CET), and
  no protocol source for idea content was found.
- **Data path:** Muse backend (`muse.ai`). Evidence it is not in the
  protocol: no MEX operation, app-state collection, or bot-metadata
  field mentions ideas; the only trace is the feature flag
  `ai_hatch_ideas_enabled` in `wacore/src/iq/abprops.rs` (a gate, not
  data).
- **Replicable:** no. Native page (variant 2): the row opens an
  in-client page stating the section lives in the Muse account and
  is not available in ZapFast; no outbound link.

### Biblioteca (Library)

- **What it does in the app:** the user's saved Muse content
  (chats/threads and saved items, per the Muse app's structure). The
  capture shows only the row and its shapes icon; the contents of the
  Library view were **not verified** — same limitation as Ideas.
- **Data path:** Muse backend. No protocol source for library content
  was found. The closest protocol objects are the AI-thread app-state
  collections (`AI_THREAD_PIN`, `AI_THREAD_RENAME`,
  `AI_THREAD_DELETE` in `wacore/appstate/src/schemas.rs`), which sync
  pin/rename/delete of WhatsApp AI threads — thread management, not
  the Muse library — so they do not back this view.
- **Replicable:** no. Native page (variant 2): the row opens an
  in-client page stating the section lives in the Muse account and
  is not available in ZapFast; no outbound link.

### Conectores (Connectors)

- **What it does in the app:** connects Muse to third-party services
  (Google Drive, etc.) and shows their state. Contents of the
  Connectors view were **not verified** directly; what is verified:
  - A bot message in the chat carries the link "Connect Google Drive"
    with href `https://agent.meta.ai/connectors/connect/google_drive`
    (seen in the Web chat capture and the mobile capture's chat
    behind the panel). Connector onboarding happens through
    `agent.meta.ai` links inside chat messages, which zapfast already
    renders as clickable links.
  - `BotLinkedAccountsMetadata` (`waproto/src/whatsapp.proto:693`)
    arrives in bot metadata and lists linked accounts, with an error
    code — the only protocol-visible trace of linked services.
  - Feature flags `ai_hatch_connectors_enabled`,
    `ai_hatch_connectors_supported_types` (default
    `"oauth, consent_only"`), `ai_hatch_custom_connectors_enabled`,
    `ai_hatch_first_party_connectors_enabled`,
    `ai_hatch_whatsapp_connector_enabled` in
    `wacore/src/iq/abprops.rs` gate the feature; they carry no
    connector list or state.
  - No MEX operation mentions connectors.
- **Data path:** the connector list and its state live in the Muse
  backend; only the per-service connect links surface in chat.
- **Replicable:** partially. What works: connect links arriving in
  bot messages are clickable, and linked-accounts metadata is
  readable when a message carries it. A native connectors list with
  real state is not replicable. Native page (variant 2): the row
  opens an in-client page stating the section lives in the Muse
  account and is not available in ZapFast; no outbound link.
  **Option for Hugo, not implemented silently:** outbound links to
  the `agent.meta.ai/connectors/connect/<service>` pattern are only
  known for Google Drive; other services' URLs are unverified.

### Espacios de trabajo (Workspaces)

- **What it does in the app:** the user's Muse workspaces/spaces
  (the app's spaces list). Not in the mobile menu capture and not in
  Web's panel: it is a variant-2 addition so the menu covers the
  spaces the app shows, in the same place as the other sections.
- **Data path:** Muse backend. The only protocol trace is the flag
  `ai_hatch_space_enabled` (and `ai_hatch_space_public_in_app_enabled`)
  in `wacore/src/iq/abprops.rs`.
- **Replicable:** no. Native page (variant 2): the row opens an
  in-client page stating the section lives in the Muse account and
  is not available in ZapFast; no outbound link.

### Actividad (Activity)

- **What it does in the app / Web:** a read-only log of the agent's
  actions, grouped by day (Hoy/Ayer), each entry with an icon, a
  title, a description and a time (verified in Web:
  `muse-web-actividad-1.png` — entries "Revisa…", "Buscar…",
  "Actuali…", "Verific…", "Añadir…", "Probar…", "Aclara…", times
  11:31 down to 07:05, "Ayer" 23:21). Clicking an entry opens no
  detail. A "Cargando" spinner shows while it loads.
- **Data path:** Muse backend only. Evidence: no MEX operation, no
  app-state collection, and no bot-metadata field carries an activity
  feed. `HatchMetadataSync.data`
  (`waproto/src/whatsapp.proto:2625-2629`) is opaque bytes with no
  consumer in `whatsapp-rust` — the sync channel exists, but its
  schema is not in the protocol code, so no activity data can be
  read from it.
- **Replicable:** partly, with local data only (variant 2). The
  Muse backend's own activity log is still not exposed to
  companions, but the page shows what this client knows: the link
  state, whether the bot is typing or recording right now, and the
  last messages of this chat, newest first, with time, sender and
  first line. The layout (day sections, icon + title + description
  + time, no detail on click) is documented above so a future native
  view can match it if a data source appears.

### Nuevo espacio (New space)

- **What it does in the app:** creates a workspace/space in the Muse
  app. The capture shows the row (+ icon) and the app's own
  description: "Personaliza tu aplicación. Mantén presionadas las
  pestañas de arriba para reordenarlas o añade un nuevo espacio para
  las cosas que te importan." Tab reordering has no equivalent in
  zapfast (there are no tabs above the menu), so only the row does
  anything here.
- **Data path:** Muse backend. The only protocol trace is the flag
  `ai_hatch_space_enabled` (and `ai_hatch_space_public_in_app_enabled`)
  in `wacore/src/iq/abprops.rs`.
- **Replicable:** no (creation needs the backend). Native page
  (variant 2): the row opens an in-client page stating spaces cannot
  be created here; no outbound link.

## WhatsApp Web panel sections (kept in the info panel)

These exist in Web's "Info. del contacto" panel but not in the mobile
menu. They stay in zapfast's bot info panel, in Web's order.

### Historial de aprobaciones (Approval history)

- **What it does in Web:** 6 entries "Sitio siempre permitido" (SSH
  to the tower, Tailscale). The detail dialog has only "Cerrar" — it
  does not revoke.
- **Data path:** Muse backend. No protocol source found (the only
  approval-adjacent flag is
  `ai_hatch_approval_history_enabled` / `ai_hatch_approval_notification_enabled`
  / `ai_hatch_hitl_approval_in_notification_enable` in abprops).
- **Replicable:** no. Native page (variant 2): the row opens an
  in-client page stating the section lives in the Muse account and
  is not available in ZapFast; no outbound link.

### Tareas programadas (Scheduled tasks)

- **What it does in Web:** one daily task, "Recorrido por las
  funciones de Agentic", 15:04, not yet executed; options "Editar en
  el chat" / "Eliminar".
- **Data path:** Muse backend. Partial protocol trace only:
  `BotReminderMetadata` (`waproto/src/whatsapp.proto:1001`) arrives
  per message (name, next trigger, frequency, action) — a single
  reminder attached to a message, not the task list. The flag
  `ai_hatch_scheduled_tasks_enabled` gates the feature.
- **Replicable:** no (list, edit and delete need the backend).
  Native page (variant 2): the row opens an in-client page stating
  the section lives in the Muse account and is not available in
  ZapFast; no outbound link.

### Suscripción a Muse (Muse subscription)

- **What it does in Web:** read-only — free plan, weekly limit resets
  14 Dec, usage bar at 1 %. (The panel subtitle reads "Plan gratuito
  • 1% utilizado".)
- **Data path:** partly in the protocol, unverified live:
  - MEX `fetch_subscriptions` (`WAWebFetchSubscriptionsQuery`, doc id
    `29102521762691581`, in `wacore/src/iq/mex_operations.rs`)
    returns subscriptions with tier/status plus feature flags with
    limit and expiration. Whether it returns the *Muse* subscription
    (vs WhatsApp's own) is **unverified** — it needs a live call.
  - `BotQuotaMetadata` (`waproto/src/whatsapp.proto:988`) arrives in
    bot metadata: per-feature remaining quota + expiration.
  - App-state collection `SUBSCRIPTIONS_SYNC_V2`
    (`wacore/appstate/src/schemas.rs:1491`, account scope) syncs
    subscription state; whether the phone syncs Muse data through it
    is **unverified**.
  - Abprop `ai_hatch_manage_subscription_url` (default
    `"https://www.whatsapp.com/"`) carries the per-account manage URL
    — but `Client::ab_props()` is `pub(crate)` in whatsapp-rust
    (`src/client/iq_ops.rs:95`), so zapfast cannot read it without a
    library change (public accessor + watching the prop), which is
    out of this worktree.
- **Replicable:** not yet — candidates exist but none is verified
  live. Native page (variant 2): the row opens an in-client page
  stating the section lives in the Muse account and is not available
  in ZapFast; no outbound link.

### Controles de datos (Data controls) and Desconectar de Muse

- Seen in Web's panel list; not implemented in zapfast. Data controls
  (toggle "Ayuda a mejorar nuestros modelos" off, Import memory,
  Download data, "Restablecer Muse" — destructive, never touched)
  are Muse-backend settings; the only protocol trace is the flag
  `ai_hatch_data_controls_enabled`. "Desconectar de Muse" has no
  zapfast equivalent and is not implemented. Both are recorded here
  so they are not silently dropped.

## Chat header and messages (verified in Web and the mobile capture)

- **Name:** "Muse" with a blue verified checkmark in the header, the
  chat list and the panel. zapfast resolves the name through the MEX
  direct lookup (`fetch_bot_profiles_gql`, see
  `src/backend/worker/bot_names.rs`); the directory path returns 403
  and is only a fallback. **Gap:** zapfast has no verified-badge
  concept anywhere in its UI (no `verified` flag on contacts), so the
  checkmark is not drawn — a client-wide addition, out of this task.
- **Avatar:** the beige blob character. No image URL was exposed by
  either capture, so nothing is hardcoded; the picture arrives
  through the normal profile-picture protocol path like any chat's.
- **Typing / thinking:** `AI_METADATA_OPERATION` stanzas that used to
  fall through now raise the existing typing indicator
  (`src/backend/worker.rs`, `clear_bot_typing`); the
  thinking/generating distinction is not representable because
  `HatchMetadataSync.data` is opaque (see Activity above).
- **Rich replies:** images, maps, GIFs and reels from the rich
  response are now filed as typed parts instead of being dropped
  (`src/backend/worker/bot_replies.rs`); link previews are fetched
  for incoming bot links; Markdown headings, numbered lists, tables
  and `---` rules render (`src/markup.rs`); call buttons are hidden
  in bot chats (`src/ui/conversation.rs`).
- **"Connect Google Drive" link:** renders as a normal clickable
  link in the bot message; no special handling was needed.

## What changed vs the earlier plan

- The 11:40 Web material removed the (invented) Connectors and
  Workspaces rows from the bot info panel: Web's panel has no such
  sections. The 11:44 mobile capture restores them — but as the
  mobile app's Muse menu, triggered by tapping the bot's photo, not
  as Web panel rows. zapfast now has both, each in its own place:
  the info panel keeps Web's four rows (Activity, Approval history,
  Scheduled tasks, Muse subscription); the new Muse menu
  (`InfoView::BotMenu`, opened from the header photo) holds Ideas,
  Library, Connectors, Activity and New space, in the capture's
  order, with the divider, the app's description text, and the
  photo + "Muse" footer.
- Connectors and spaces are therefore **not** invented as native
  zapfast features: their rows are honest outbound links, and this
  document states per section what is and is not replicable.

## Variant 2 (`feat/variant-2-mediaretry-hybrid`)

- The outbound-link bridge is gone: every menu and panel row opens
  a page rendered inside zapfast (`InfoView::BotSection`), never a
  browser. Activity is backed by local data (link state, live
  typing/recording, the chat's recent messages); every other section
  renders an honest "not available in ZapFast" page. No `muse.ai`
  link remains in the bot UI.
- The menu gains a Rename row (the saved name is the header's name,
  so that is where "Jarvis" is set) and a Workspaces row; the info
  panel keeps Web's four rows, now native too.
- The header never shows the bot's push name: `App::person_name_of`
  skips push names for bots and tilde-prefixed chat names, so the
  order is saved contact name, profile name, "AI assistant" — never
  "~Meta AI". Test: `a_bot_is_never_shown_as_tilde_meta_ai`.
