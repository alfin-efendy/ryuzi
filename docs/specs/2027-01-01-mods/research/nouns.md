# nouns: which nouns and methods does `$` have in 2.1.358, and which Ryuzi part does each need?

> Research note of 2027-01-01 for [the spec of mods](../spec.md), which answers the questions at its end. `T/docs-358` holds the files that Claude Code 2.1.358 unpacks for its `plugin-authoring` skill, and `T/strings-2.1.358.txt` the strings of its executable. They are the vendor's and are not in this repository. The type file has the SHA-256 `f4267a79ac92217a5bd95d326197233728de96e9080a58e3d17052713aa43ed5`.

D = `T/docs-358/claude-code.d.ts-49630be7.txt`. E = `crates/ryuzi-engine/src`. U = `apps/cli/src/adapters/input/tui`.

## Answer

- `$` is `CoreEngineInterface` (D:3196-5472): the `plugin` data member and 23 nouns. `EngineInterface` only extends it (D:7069).
- The set is open: a plugin adds its own nouns (D:7062-7067, 11624-11637) and may withhold one (D:7072-7078). `on` is not on `$`.
- A mod's `$.tool.call`, `$.mcp.call` and, as far as the types say, `$.fs`, `$.process` and `$.http` open no permission dialog (see Permission). `$.agent.call` does go through the dialog and rules (D:4573-4576).
- The gate is hooks and organization policy, not a grant in the manifest.
- Ryuzi has a subsystem behind most nouns. It has none for `theme.set` scenes, `audio`, `telemetry`, `store`, `state`, `wasm`. It runs no mods and ignores `modules` silently (f10 `ledger.md:81`, ticket 73).

## Details for the spec

"Has part" means the underlying subsystem exists, not the mod API. "no" rests on searches of `crates/` and `apps/`. "Elsewhere" = only meaningful off the terminal or with vendor services.

| Noun (D line) | Methods | Does | Ryuzi part needed | Has it? Evidence | Elsewhere? |
|---|---|---|---|---|---|
| plugin (3200) | `name`, `root` (values) | The mod's own identity | Plugin loader | yes: E/adapters/output/plugins.rs:68 | no |
| ui (3219) | notice, invalidate, blit, resolve, log, ask, toast, notify, cancelNotify, status, open, close, panes, place, render, scroll, focus, copy, selection, view | Draws, prompts, notifies, manages panes | TUI renderer and mod element host, panes, dialogs, notifier, selection | partly: questions (E/application/tools/question.rs:25), notifier (U/terminal/notify.rs:66), copy of a selection (U/shell.rs:1611-1614); no plugin panes, bands or toasts | `cancelNotify` needs a host (D:3385-3391); `blit` is terminal only |
| theme (3582) | set, clear | One session-wide look: backdrop, colors, sound, message style | Theme engine | partly: built-in and custom themes (U/theme.rs:52, E/adapters/output/themes.rs:21); no scenes | yes, mostly desktop/mobile (D:3586-3595) |
| model (3626) | complete, stream, fork, classify | Completions on the session's client and credentials | Provider port, cost accounting, cache-sharing fork | partly: E/application/chat.rs:280; `/btw` side question has no effect (f05 `ledger.md:28`) | no; model aliases such as `haiku` are vendor names |
| audio (3740) | play, speak | Plays clips, speaks text | Audio adapter | no: no audio crate or player found | partly: terminal `play` works on macOS only (D:3745-3752) |
| mcp (3783) | call, connect | Uses and connects MCP servers | MCP adapter | yes: E/application/tools/mcp.rs:27 | no |
| session (3846) | messages, cwd, root, model, turns, id, repo, surfaces, surface, usage, version, info, machine, redact, waitUntil, compact, load, send, append, authorize, identity | Reads and changes the session | Driver, journal, compaction, messaging, usage, masking | partly: journal (E/application/session.rs:151), masking (E/application/chat/mask.rs:61), compaction (U/conversation.rs:1403) | `authorize` and `identity` are Anthropic sign-in (D:4145-4176) |
| turn (4181) | abort | Cancels the main running turn | Turn driver cancel | yes: E/application/driver.rs:2787 `interrupt` (a call by turn id not checked) | no |
| prompt (4203) | submit, read, media, fill, paint, suggest, compose | Submits prompts; reads and decorates the prompt box; composes the system prompt | Driver queue, composer, prompt assembly | partly: composer (U/composer); no prompt suggestion (f05 `ledger.md:48`) | no |
| tool (4293) | list, call, check, register | Lists, runs, checks, adds tools | Tool registry, permission policy, dynamic tools | partly: E/application/tools.rs, E/application/policy.rs; no run-time registration found outside MCP | no |
| command (4406) | list, run, register | Slash commands | Command registry | partly: E/adapters/output/commands; run-time registration not found | no |
| config (4456) | list, set | Rows of `/config` | Settings menu | no: Ryuzi lists `/config` but does not run it (f09 `ledger.md:49`) | no |
| telemetry (4487) | log, mark | Vendor rows and operator collector records | OpenTelemetry export | no: f14 `ledger.md:9` unmeasured, no code found | yes: `to: anthropic` and `mark` |
| agent (4534) | spawn, call, list, limits, register | Subagents and agent types | Agent runner | partly: E/application/tools/agent.rs:609; run-time type registration not found | no |
| fs (4680) | read, write, remove, rename, copy, list, exists, stat, ancestors | File access in the engine process | Guarded file adapter with versions and locks | partly: E/adapters/output/files.rs, instructions.rs; no versioned write found | no |
| store (4894) | get, set, delete, keys | Per-plugin persistent JSON | Key-value file store | no (only the plugin data folder, plugins.rs:68) | no |
| state (4945) | get, set | Session values that redraw their readers | Host state with subscriptions | no | no |
| clock (4990) | now, sleep, after, every | Time and timers | Runtime timers | partly: timers in engine (E/application/tools/cron.rs); none for a JS host | no |
| http (5033) | fetch, stream | Host network requests | HTTP client, proxy and policy | partly: E/adapters/output/http.rs; not checked for streaming or Unix sockets | no (`auth` handle is Anthropic) |
| process (5112) | run, spawn, hookEnv, open, send, end, read, signal, close | Runs and holds child processes | Process adapter, sandbox | partly: E/adapters/output/tools.rs:619; no sandbox (f08 R61 deferred) | CLI only (D:5107) |
| settings (5242) | read | Merged or per-source settings | Settings adapter | yes: E/adapters/output/settings.rs | no |
| env (5299) | get, set | Process environment | Environment port | partly: settings `env` read and write (E/adapters/output/settings.rs:151, 209); no guarded set found | no |
| vcs (5329) | detect, diff, isolate, list, status, release | Version control and worktrees | Git and worktree adapter | yes: E/adapters/output/git.rs:12-15 | no |
| wasm (5426) | compile | Compiles WebAssembly in the mod's environment | JS runtime with WebAssembly | no: `rquickjs` only (`crates/ryuzi-engine/Cargo.toml`, line 54); QuickJS has no built-in WebAssembly (general knowledge, not checked) | no |

### Permission

- `$.tool.call`: hooks, permission check, tool. No dialog, no classifier; every ask becomes allow, and deny rules at every level, managed ones included, do not cover it (D:4311-4321). PreToolUse, `tool.check` and `tool.call` hooks, the tool itself and some credential guards can still deny (D:4321-4327). `allowManagedModsOnly` stops a person's mod loading (D:4319).
- `$.mcp.call`: "No permission prompt: ... is the grant" (D:3789-3790).
- `$.fs`: any absolute path; "where one may go is an `fs.*` hook's to say" (D:4673-4674). Network paths are rejected; untrusted background folders get extra limits (D:4674-4678).
- `$.process`: runs as the user (D:5107). `sandbox: true` is opt-in and rejects on Windows (D:12884-12891).
- `$.agent.call` meets hooks, dialog and classifier as the model's call does (D:4573-4576).
- A registered tool, called by the model, passes the permission check at `tool.run`; a `tool.call` hook answer skips it (D:4368-4370). Deny rules remove it (D:4375-4377).
- Manifest: no capability grant found. `network.hosts` "allows nothing" (D:11611-11615). `userConfig` only configures (D:11640).
- Controls: a `plugin.register` hook sees the scanned `uses` and `provides` and may refuse or narrow (D:11741-11875). `env` names and `state` keys must be literals (D:5295-5297, 4951). `sec-default` and `privacy` built-ins withhold some calls from a person's mods (D:4168, 4333).

### Limits

| Where | Limit | D line |
|---|---|---|
| module files | 1 MiB each, 8 MiB with imports | 8026 |
| hook budget | 10 s (40 s without JIT); `.catch` 1 s (15); linger 5 s | 7959-7979 |
| `$` calls held | 30 s on `tool.list`/`ui.render`; 10 s `plugin.register`; 20 min on tool events | 7938-7945 |
| ui redraw | 10/s; 30 for pane, band, prompt hint; blit 120/s taken | 3238, 3265 |
| ui text | log: 10,000 to debug, 2,000 drawn; toast/status 2,000 (10,000 remote); notify to host 1,000; 50 waiting toasts; 2–4 ask options | 3308-3403 |
| pane id | 1–64 characters | 3422 |
| fs | 4 MiB per read or write; copy any size | 4674, 4782 |
| store | 4 MiB JSON per plugin | 4912 |
| state | 100,000 chars a value; 256 values, 400,000 chars a plugin | 19265 |
| process | timeout 30 s, max 10 min; 4 MiB per stream; send 4 MiB, 256 calls or 16 MiB waiting; 1,048,576 chars unread | 5123-5201, 12947 |
| http | 30 s default, 10 min max; body 4 MiB | 5047, 8082 |
| prompt.media | 4 MiB a call | 4230 |
| session | messages 4096; redact 100,000 chars; waitUntil 30 s | 3862, 4042, 4054 |
| tool | description 4096 chars (16,384 via ToolSearch) | 4379 |
| agent | concurrent 64 (32 on small or some hosted); depth by env | 362-376 |
| model | maxTokens default 1024 (16,384 thinking); media and tools 3.5 MiB | 9280, 9336 |
| telemetry | burst 100, 10/s a plugin | 4496 |
| audio | remote clip PCM WAV ≤1 MiB; speak 4096 chars | 3750, 19119 |
| wasm | 64 MiB | 5434 |

Only a sample of UI element, theme and shader limits exists here; they belong to the UI scouts.

## Not found

- A manifest permission or a per-mod consent dialog for `$.fs`/`$.process`: searched D, the long and short texts for permission, grant, manifest, consent, trust. Install-time trust prompts: not checked.
- An explicit sentence that `$.fs`/`$.process`/`$.http` never prompt: the conclusion rests on the absence of any, plus the lines above.
- Runtime behaviour: not tried. 2.1.337 code was not read.
- Ryuzi "partly" and "not found" rows come from file names and targeted searches, not a full reading.

## Questions for the user

- Should Ryuzi copy that mod calls skip permission prompts and deny rules? It is reference behaviour and weakens the user's own rules (D:4311-4321).
- What should vendor-bound members (`session.authorize`/`identity`, vendor telemetry, model aliases) answer with other Providers?
