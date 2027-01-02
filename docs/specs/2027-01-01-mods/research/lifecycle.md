# lifecycle: a mod from folder to Session and out (2.1.358)

> Research note of 2027-01-01 for [the spec of mods](../spec.md), which answers the questions at its end. `T/docs-358` holds the files that Claude Code 2.1.358 unpacks for its `plugin-authoring` skill, and `T/strings-2.1.358.txt` the strings of its executable. They are the vendor's and are not in this repository. The type file has the SHA-256 `f4267a79ac92217a5bd95d326197233728de96e9080a58e3d17052713aa43ed5`.

REF = `T/docs-358/reference-ec7a1dc1.md`, SKILL = `T/docs-358/SKILL-c3744bc6.md`, STR = `T/strings-2.1.358.txt`, DTS = the 358 type file; `chunk-*` = 2.1.337 (358 may differ).

## Answer
- A mod: `hooks/hooks.json` `modules`, one path per plugin (chunk-w5hzhzjk; REF:11-14).
- Only mods Claude writes in the session's mods folder need a yes; other sources load without asking (SKILL:16; REF:130).
- Switches and policy override consent (`Oo` chunk-py4dtkmt; `Nnn` chunk-apeq4vjx).
- Reload reruns `register` and `session.start`; `$.state`, `$.store` survive, module variables do not (SKILL:18).
- `validate` reads source; `test` runs `*.test.ts(x)`; `init` does not make a mod (REF:9).

## Details for the spec

### Load
1. Sources: installed, `--plugin-dir`, skills folders (`.claude/skills/<name>`, user and project), claude.ai-synced, built-in, `~/.claude/dev-mods/<session>/<mod>/` (REF:130; STR:887822; `yV` chunk-ey750h87, `zeo` chunk-a0a69nht).
2. Read `.claude-plugin/plugin.json`, `hooks/hooks.json`, module (`.ts .tsx .jsx .js .mjs .cjs .mts .cts`; ESM; no `import()`) (REF:11-14).
3. Nothing loads, per plugin, in order: rollout off; managed `disableAllHooks`; tool-server container; rollout unanswered; `--bare`; managed-only; organization settings unread; then reserved name or untrusted project folder (`Nnn`, `gIo`). Of two same-named plugins only the first loads (STR:899502).
4. Source is scanned, then run with no Node/DOM (REF:23).
5. Tier (`prepend`, `user`, `append`, `builtin`) follows how it loads (REF:108-111).
6. `register(on, options)`, `session.start`; options from `pluginConfigs` (REF:132).
7. Disable/uninstall: `session.end` reason `unload`; reload/update raise nothing (REF:27).

### Switches
| Name | Effect | Evidence |
|---|---|---|
| `--plugin-dir <dir>` (repeatable) | load for this session | REF:130 |
| `CLAUDE_CODE_PLUGIN_DIRS` | same, path list; process env or user settings `env`, never project | REF:130 |
| `CLAUDE_CODE_PLUGIN_DIR_WATCH` | unset: watch if interactive; `1`: also long-lived headless; `0`: off | REF:131; `MIa` chunk-fr35snwj |
| `${CLAUDE_DEV_MODS_DIR}` | skill-text placeholder for the mods folder, not a user variable | `Uta` chunk-py4dtkmt |
| `CLAUDE_CODE_ENABLE_FUNCTION_HOOKS` | only in env name lists; no effect found | STR:878493 |
| flag `tengu_plugin_hooks_modules` (default on) | turns people's mods off | `zA` chunk-55dajbje |
| `--bare` | installed unmanaged mods off; built-ins load | `Nnn` |
| `--safe-mode`, `CLAUDE_CODE_SAFE_MODE` | person's off; built-in and managed load | `Ds`, `_Io` |
| `disableAllHooks` (user) | only managed and built-in; no dev mods | `Nnn`, `$o` |
| `disableAllHooks` (managed) | all installed off; built-ins load | STR:899219 |
| `allowManagedHooksOnly` | only managed and built-in | `Nnn` |
| `disableSideloadFlags` | forbids `--plugin-dir` loading and dev mods | STR:875474; `MF` |
| marketplace policy blocking local folders | no dev mods | `oGe`, `$o` |
| `allowManagedModsOnly` | only the organization's mods | STR:890888 |
| `forceHotReloadPrompt` | asks before a dev mod loads, in every mode | REF:55; chunk-bh2p879x |
| `prependPlugins`, `appendPlugins` | seat a mod around the user tier; user-settings use set aside for Team/Enterprise and similar | REF:109-111 |
| `strictPluginOnlyCustomization` | no effect on mods found (its messages concern MCP, skills, memory) | STR:891946, 896375 |

Dev mods are also off in `dontAsk`, an untrusted workspace, sessions running untrusted code, and diskless cloud sessions (`Oo`).

### Consent (dev mods)
- The watch starts when the authoring skill loads; the first file written triggers (SKILL:16).
- `bypassPermissions`, or `auto` with its classifier: on, unasked, unless declined. `dontAsk`: neither. Other modes: asked once; no rule or hook answers (SKILL:16; `C()`).
- Header `Mods`, "Turn on the mods Claude writes in this session?": `How does this work?`, `Turn them on`, `Not now` (`ao` chunk-py4dtkmt).
- Typed answer declines. Dismissed: asked again; three non-picks or nobody to ask: off (SKILL:16).
- Yes lasts the session, restarts included (`LCa`). `Not now`: nothing new until next session start, then unasked.
- Organization prompt: `Turn them on`/`Not now`; otherwise no part of the plugin loads (REF:55).

### Hot reload
- Watched: dev-mods, `--plugin-dir`, skills folders; links followed (REF:130,134).
- Turn-time saves reload once at turn end, or before the plugin's own tool/command runs. Otherwise after quiet (~0.25 s; dev-mods 2 s, `bo`) (REF:131).
- Unchanged text: none. Failed reload: old version stays (REF:102,131).
- Timers stop; `$.process.open` children end; `userConfig` changes reload (REF:131-132,333).
- A load that would rewrite the prompt cache waits for `/reload-plugins` (`Wo`).

### Files written beside a mod
`.claude-plugin/types/` (API, tools, MCP tools, dependency contracts), `tsconfig.json`, `.gitignore`; only in dev-mods or hot-reloaded folders (REF:42-54,170).

### `plugin validate <path>`
`--strict`, `--json`; exit 0 pass, 1 fail, 2 unexpected (chunk-z1mp3hbr). Reports hooks, calls, `$` nouns added/withheld, gating hooks and `.catch`, registered names, telemetry streams; checks `$.state` against the contract. Not a security boundary (REF:66-124).

### `plugin test [dir]`
- Default current folder; only `--help`. Recursive, skips `node_modules` and dot folders, max 1000 files (chunk-z06b77c0).
- A child per file, parallel up to CPU count, 600 s each; `user` tier.
- Output `(pass)/(fail) title [ms]`, counts, "Ran N tests across M files". Exit 1 on failure, no files, bad argument, unloadable mod.
- Refused when hooks modules are off (STR:902654).
- Kit: `test`, `describe`, `expect`, `mock` (clock, store, env, session), `tier`; `plugins`, `options`, `timeoutMs` (5000); drives UI and `classic` events (DTS:24516-25690).

### Failures
- `hooks module did not load: <reason>` (`pre` chunk-apeq4vjx).
- `<plugin>: <event> hook skipped: <reason>`; chain continues unless `.catch` (REF:136).
- Hot-reloading sessions show a dim line; else debug log; `claude -p` text: stderr for `--plugin-dir`; headless host: `ui_log`; authored mods also notify the model (REF:131,137; SKILL:55).

### Share and install
A repo with `.claude-plugin/marketplace.json`; `/plugin install <mod> --marketplace <owner>/<repo>` (or `claude plugin install`): confirm source, scope, active at once. Relative-path entries of folder marketplaces are read in place; others are copies (update, then `/reload-plugins`). Cloud chat: `<mod>.plugin` zip. Secrets scanned first (REF:134,145-199).

## Not found
- 358 code for gate order, consent, watcher, runner (337 read).
- Cleanup of old `dev-mods` folders (not searched deeply).
- `plugin init` file list (components only, `IMo` chunk-50br8h1h).
- Running anything: not tried.

## Questions for the user
1. Copy the remote kill switch or drop it?
2. Which managed-policy switches does Ryuzi need?
3. Read Claude Code's installed mods (`~/.claude`) or only Ryuzi's folders?
