# Surface: F03 Command and mention discovery

Every item that the extraction method of the root spec ([product-parity](../../2026-12-17-product-parity/spec.md), "The reference extraction method") returns for F03, with its owning requirement of [spec.md](../spec.md). The ownership rules of this family are in spec.md, "Ownership in this family".

| Item | Kind | Reference evidence | Requirement |
|---|---|---|---|
| `--disable-slash-commands` | option | chunk-ht86dyvc.js: ".option("--disable-slash-commands","Disable all skills and commands"" | R10 |
| `/help` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"help",description:"Show help and available commands",argumentHint:"[command]"" | R17 |
| `/mcp__` | slash-command | chunk-bh762e2f.js: "type:"prompt",name:"mcp__"+Un(e.name)+"__"+M.name" | R16 |
| `fileSuggestion` | setting-key | chunk-w5hzhzjk.js: "fileSuggestion:()=>u({type:x("command"),command:n()}).optional().describe("Custom file suggestion configuration for @ mentions")" | R27 |
| `respectGitignore` | setting-key | chunk-w5hzhzjk.js: "respectGitignore:()=>M().optional().describe("Whether file picker should respect .gitignore files" | R21 |
| `(agent)` | other | chunk-7efwbsvy.js: "${Se.agentType} (agent)" | R25 |
| `.ignore` | other | chunk-bvx2hrjb.js: "s=[".ignore",".rgignore"]" | R21 |
| `.rgignore` | other | chunk-bvx2hrjb.js: "s=[".ignore",".rgignore"]" | R21 |
| `/allowed-tools` | other | chunk-apeq4vjx.js: "name:"permissions",aliases:["allowed-tools"]" | R5 |
| `/android` | other | chunk-apeq4vjx.js: "name:"mobile",aliases:["ios","android"]" | R5 |
| `/app` | other | chunk-apeq4vjx.js: "name:"desktop",aliases:["app"]" | R5 |
| `/bashes` | other | chunk-apeq4vjx.js: "name:"tasks",aliases:["bashes"]" | R5 |
| `/bg` | other | chunk-2r1tn8qs.js: "name:"background",aliases:["bg"]" | R5 |
| `/break-reminder` | other | chunk-apeq4vjx.js: "name:"wellbeing",aliases:["breaks","break-reminder","downtime"]" | R28 |
| `/breaks` | other | chunk-apeq4vjx.js: "name:"wellbeing",aliases:["breaks","break-reminder","downtime"]" | R28 |
| `/checkpoint` | other | chunk-apeq4vjx.js: "name:"rewind",aliases:["checkpoint","undo"]" | R5 |
| `/continue` | other | chunk-apeq4vjx.js: "name:"resume",get description(){return"Resume a previous session"},aliases:["continue"]" | R5 |
| `/cost` | other | chunk-apeq4vjx.js: "name:"usage",aliases:["cost","stats"]" | R5 |
| `/downtime` | other | chunk-apeq4vjx.js: "name:"wellbeing",aliases:["breaks","break-reminder","downtime"]" | R28 |
| `/ios` | other | chunk-apeq4vjx.js: "name:"mobile",aliases:["ios","android"]" | R5 |
| `/marketplace` | other | chunk-apeq4vjx.js: "name:"plugin",aliases:["plugins","marketplace"]" | R5 |
| `/memory-pause` | other | chunk-apeq4vjx.js: "name:"pause-memory",aliases:["memory-pause","toggle-memory"]" | R28 |
| `/name` | other | chunk-apeq4vjx.js: "name:"rename",aliases:["name"]" | R5 |
| `/new` | other | chunk-apeq4vjx.js: "old one stays in /resume",argumentHint:"[name]",aliases:["reset","new"]" | R5 |
| `/peers` | other | chunk-p24nzdnr.js: "name:"list-agents",aliases:["peers"]" | R5 |
| `/plugins` | other | chunk-apeq4vjx.js: "name:"plugin",aliases:["plugins","marketplace"]" | R5 |
| `/quit` | other | chunk-apeq4vjx.js: "name:"exit",aliases:["quit"]" | R5 |
| `/rc` | other | chunk-r389hf3y.js: "name:"remote-control",aliases:["rc"]" | R5 |
| `/remote` | other | chunk-apeq4vjx.js: "name:"session",aliases:["remote"]" | R5 |
| `/reset` | other | chunk-apeq4vjx.js: "old one stays in /resume",argumentHint:"[name]",aliases:["reset","new"]" | R5 |
| `/settings` | other | chunk-apeq4vjx.js: "name:"config",aliases:["settings"]" | R5 |
| `/share` | other | chunk-apeq4vjx.js: "aliases:["share"],type:"local-jsx",name:"bug"" | R5 |
| `/stats` | other | chunk-apeq4vjx.js: "name:"usage",aliases:["cost","stats"]" | R5 |
| `/toggle-memory` | other | chunk-apeq4vjx.js: "name:"pause-memory",aliases:["memory-pause","toggle-memory"]" | R28 |
| `/tp` | other | chunk-949tvmgd.js: "name:"teleport",aliases:["tp"]" | R5 |
| `/undo` | other | chunk-apeq4vjx.js: "name:"rewind",aliases:["checkpoint","undo"]" | R5 |
| `/update` | other | chunk-apeq4vjx.js: "name:"restart",aliases:["update"]" | R5 |
| `@agent-<name>` | other | changelog 2.1.339: "`@agent-name` mentions being ignored when a period follows" | R34 |
| `Args from /` | other | chunk-7ret7g8y.js: "Args from /${no}: ${pt}" | R9 |
| `Args from disabled skill:` | other | chunk-7ret7g8y.js: "Args from disabled skill: ${ee}" | R11 |
| `Args from unknown skill:` | other | chunk-7ret7g8y.js: "Args from unknown skill: ${afe(A)}" | R7 |
| `Commands are in the form` | other | chunk-7ret7g8y.js: "let g="Commands are in the form" | R8 |
| `Couldn't write to @<name>'s inbox` | other | chunk-7efwbsvy.js: "Couldn't write to @${U.recipientName}'s inbox" | R29 |
| `git ls-files --recurse-submodules` | other | chunk-bvx2hrjb.js: "["-c","core.quotepath=false","ls-files","--recurse-submodules"]" | R21 |
| `Help dialog dismissed` | other | chunk-fzk5qmt5.js: "t("Help dialog dismissed",{display:"system"})" | R17 |
| `No commands match` | other | chunk-7efwbsvy.js: "No commands match "${Hr}"" | R3 |
| `No custom commands yet` | other | chunk-fzk5qmt5.js: "title:"Browse custom commands",emptyMessage:"No custom commands yet"" | R17 |
| `Sent to @<name>` | other | chunk-7efwbsvy.js: "text:`Sent to @${U.recipientName}`" | R29 |
| `Skipping the fileSuggestion command` | other | chunk-apeq4vjx.js: "Skipping the fileSuggestion command: nobody vouched for this folder." | R27 |
| `slack_search_channels` | other | chunk-7efwbsvy.js: "var dZ="slack_search_channels"" | R33 |
| `Unknown command:` | other | chunk-7ret7g8y.js: "Unknown command: /${Rt}. Did you mean /${Et}?" | R7 |

## Completeness

Searched, on 2026-12-18 in the `modules/` folder of the reference build 2.1.337, with the commands of the root spec; every count equals the root spec's count of the same day:

- `option`: 124 `.option(` registrations and 121 `new wi(`/`new ekt(` lines over the five option files. F03 takes `--disable-slash-commands`. `--prompt-suggestions` and `--accept-command` were read and left to the families of their subjects.
- `subcommand`: 77 `.command(` lines. None is F03's.
- `slash-command`: 101 names. F03 takes `/help` and the computed tool server prompt command `mcp__`. The other 99 names belong to the families of their effect (spec D1).
- `keybinding-action`: 178 strings. None is F03's: `autocomplete:accept`, `autocomplete:dismiss`, `autocomplete:next`, `autocomplete:previous`, `command:help` and `help:dismiss` are F02's (spec D4).
- `setting-key`: 237 members. F03 takes `fileSuggestion` and `respectGitignore`. `emojiCompletionEnabled` was read and left to F02 (spec D5). The plugin manifest key `commands` and the skill keys (`disableBundledSkills`, `skillOverrides`, `skillListingMaxDescChars`) were read and left to F10.
- `env-var`: 1427 registry names and 390 `process.env` names, 1547 distinct. The names holding `SLASH`, `COMMAND`, `MENTION`, `SUGGEST`, `INDEX`, `FILE_`, `GLOB`, `RIPGREP`, `HELP`, `ALIAS`, `GITIGNORE` or `EMOJI` were read one by one. None is F03's: `CLAUDE_CODE_DISABLE_FILE_MENTIONS` turns off what a submitted mention attaches (F07), the `DISABLE_<NAME>_COMMAND` variables switch off one command each and go to that command's family, `SLASH_COMMAND_TOOL_CHAR_BUDGET` is the Skill tool's listing (F10), and `USE_BUILTIN_RIPGREP` and the `CLAUDE_CODE_GLOB_*` names are the search tools' (F08).
- `hook-event`: 35 names. None is F03's.
- `tool`: 52 files and 93 definitions. None is F03's, so `tool-input-key` was not read for F03.
- `message-subtype`: 83 pairs and 5 result variants. All are F01's (f01 D1); `system/commands_changed` is among them.
- `control-subtype`: 111 and 177. None is F03's; they belong to F11.
- `other`: the aliases of the built-in command descriptors, read in the descriptors of the 101 slash-command names (spec D3), the five aliases of the two disabled commands withdrawn under R28 (product-parity/D46); the unknown, lone-slash, refusal and disabled-command notices in `chunk-7ret7g8y.js`; the menu's no-match row in `chunk-7efwbsvy.js`; the help panel's strings in `chunk-fzk5qmt5.js`; the agent label in the @ list; and the @ file index's ignore files and git command in `chunk-bvx2hrjb.js`.

Not reached:

- The aliases of bundled prompt commands registered through a helper call (`checkup` of `/doctor`, `routines` of `/schedule`, `proactive` of `/loop`, `review` of `/code-review`, `setup-cowork`, `ship` and `ship:steward`) belong with those commands to their families and are not listed here.
- `CLAUDE_CODE_USE_NATIVE_FILE_SEARCH` is registered in `chunk-gw03y702.js` as a boolean, and its name occurs nowhere else in the modules, so its reader could not be traced through the minified imports. It is left to F08, whose surface list takes it as a search tool's variable.
- The slash-command descriptors whose `name` follows other fields were read only where the alias search led to them (`/bug`, `/resume`, `/clear`).
- The tool server resource marker `◇` and the ` (MCP)` label of the menu were not given items of their own; R16 and R26 own them.
- The ranking code of the filter (sort keys, fuzzy score) was not quoted item by item; `crates/ryuzi-engine/src/domain/fuzzy.rs` reproduces it (ADR 0047).
