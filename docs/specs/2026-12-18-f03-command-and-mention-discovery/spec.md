---
title: "F03 Command and mention discovery: the slash command menu, the command registry, aliases and arguments, the help panel and @ mentions"
spec_id: f03-command-and-mention-discovery
status: in-progress
size: standard
created: 2026-12-18
approved: "2027-01-02 by alfin-efendy"
approved_digest: "sha256:d20cf97ad0a3e71128dc50d757558400df0eb5f53869c0365113789d5d1111d6"
language: id
published: []
tickets: ""
tracker: ""
tracker_epic: ""
---

# F03 Command and mention discovery: the slash command menu, the command registry, aliases and arguments, the help panel and @ mentions

## Summary

This family spec lists every capability of Claude Code 2.1.337 (the reference) that the root spec `product-parity` places in F03: the slash command menu, the command registry with its aliases, arguments and availability rules, the help panel, and the @ mention list with its file index. Each capability is one requirement row with its reference evidence and its scope. The state of each row and its proof live in [ledger.md](ledger.md), and every reference item of the family is listed with its owning row in [research/surface.md](research/surface.md). Agents are the main readers.

## Intent and success

The family's story, from the root spec: "As a user, I can discover commands and workspace mentions that are actually available to me." Its distinguishing observation: "Filter a selector, dismiss it, and invoke the same choice by alias or with arguments. The draft survives cancellation; unavailable or stale choices cannot execute."

The owner's words on the rewrite (2026-12-17): "tetap fokus kita rewrite claude code 1:1 dengan perbedaan hanya di provider yang agnostic".

- **SC1** An agent picks any row of `research/surface.md`, finds its requirement in this file, and, for a requirement whose scope is `in`, finds its state, proof or gap in `ledger.md`.
- **SC2** `spec.mjs check` passes on this file, and `make docs-check` reports no failure for this folder other than the open ticket cells of `ledger.md` (until the family's tickets exist) and the old ids and paths of the verbatim register part.

## Goals, non-goals, anti-goals

- Goal: every F03 item the extraction method of the root spec returns is owned by one row here.
- Goal: a user can tell from the ledger which parts of the menu, the help panel and the @ list Ryuzi matches today.
- Non-goal: what each listed command does when it runs. A command's effect belongs to the family of its subject; F03 owns how it is found, chosen, refused or completed.
- Non-goal: what a submitted mention sends to the Provider. That is F07's subject (attachments and file mentions sent as context).
- Non-goal: closing a gap or measuring the reference again. Rows without a measurement stay `unmeasured`.
- Anti-goal: a listed choice that runs after it stopped being available, or a selector that sends a request before a prompt is submitted.

## Requirements

| Id | Capability | Reference evidence | Scope |
|---|---|---|---|
| **R1** | `/` at the start of the draft opens the command menu with every available command, grouped built-in, user, project, then bundled prompt and plugin commands, each group in ASCII order, the first entry selected, Up and Down wrapping, and no request; a second `/` or a slash after a non-name character opens nothing. Letters of any script are name characters. | chunk-7efwbsvy.js: "No commands match "${Hr}""; research/register.md, the command menu and no-menu rows; changelog 2.1.352: "typing a command or skill name with accented, Japanese, Chinese, Korean or Cyrillic letters" | in |
| **R2** | The menu's five-row window, its description column (4, plus the longest name, plus 3, held at two fifths of the width plus 4), labels cut from their start and descriptions wrapped or cut by terminal cells follow the recorded rules at every recorded size. | chunk-7efwbsvy.js: "No commands match "${Hr}""; research/register.md, the menu window, narrow sizes and wide descriptions rows | in |
| **R3** | Typing after `/` filters by name, alias and description words, case-insensitively, ranked by the reference's sort keys and tie order; a filter that leads its first match selects it, and a filter with no match draws `No commands match "<filter>"`. | chunk-7efwbsvy.js: "return[U.name,z,...U.aliases??[]"; chunk-7efwbsvy.js: "No commands match "${Hr}""; research/register.md, the hints, aliases and tied matches row | in |
| **R4** | Tab completes the selected command with one space and draws its argument hint; Enter runs the selected command; commands with choices (`/color`, `/config`, `/effort`, `/mcp`, `/model`, `/plugin`, `/tui`) list argument rows that Down, Up and Tab walk and write. | chunk-apeq4vjx.js: "type:"local-jsx",name:"help",description:"Show help and available commands",argumentHint:"[command]""; research/register.md, the argument rows row | in |
| **R5** | Each built-in alias is shown as `/<name> (<alias>)` when the filter matches it, Tab writes the alias with its command's hint, the canonical command runs, and the history keeps the alias as typed. | chunk-apeq4vjx.js: "name:"exit",aliases:["quit"]"; research/register.md, the aliases row | in |
| **R6** | Esc closes an open menu and keeps the draft, the cursor and the focus; Backspace widens the filter and closes the menu with the `/`; PageUp and PageDown move nothing; Esc on the no-match row changes nothing, and Up there recalls the history. | chunk-7efwbsvy.js: "No commands match "${Hr}""; research/register.md, the menu keys and Esc in a filtered menu rows | in |
| **R7** | Submitting an unknown name adds `Unknown command: /<name>`, with `Did you mean /<suggestion>?` for a name or alias within two edits, looks the name up in its own case, adds `Args from unknown skill: <args>` with secret-like text masked, and starts no Turn and no request. | chunk-7ret7g8y.js: "Unknown command: /${Rt}. Did you mean /${Et}?"; chunk-7ret7g8y.js: "Args from unknown skill: ${afe(A)}" | in |
| **R8** | Submitting a lone `/` adds the user row `Commands are in the form /command [args]` and sends no request. | chunk-7ret7g8y.js: "let g="Commands are in the form"; research/register.md, the unknown command and lone `/` row | in; Deviates: ADR 0007 |
| **R9** | Hidden built-ins are listed only for their exact name, in any case; the names that are off for this set-up are never listed and, typed in full, give Ryuzi's not-available line followed by `Args from /<name>: <args>` with secrets masked, and no request. | chunk-7ret7g8y.js: "Args from /${no}: ${pt}"; research/register.md, the argument rows and hidden built-ins row and the `Args from` row | in; Deviates: ADR 0038 |
| **R10** | `--disable-slash-commands` empties the command list: every `/name`, built-ins included, draws the no-match row and is refused as an unknown command. | chunk-ht86dyvc.js: ".option("--disable-slash-commands","Disable all skills and commands""; research/register.md, the disabled and unavailable commands row | in |
| **R11** | A command is checked again when it runs: one disabled, removed or replaced after it was listed or selected is refused (`Args from disabled skill: <args>` with secrets masked), and a stale selection never runs another command of the same name. | chunk-7ret7g8y.js: "Args from disabled skill: ${ee}" | in |
| **R12** | User and project commands and skills join the menu with ` (user)` or ` (project)`, subfolders joined by `:`, the description from front matter or else the first body line, their argument hint, and skills marked `user-invocable: false` left out; the repository root's and a subfolder's commands both load, also in a linked worktree. | chunk-7ret7g8y.js: "Args from unknown skill: ${afe(A)}"; research/register.md, the user commands, project commands, skills and subfolder rows | in |
| **R13** | Name clashes resolve as the reference resolves them: a user command hides a project command of its name, a user command replaces a bundled skill, a user `/help` is listed beside the built-in one and runs, and a command and a skill of one name make one entry that runs the skill. A built-in entry picked in the menu runs the built-in command, also beside a skill of its name. | chunk-7efwbsvy.js: "No commands match "${Hr}""; research/register.md, the project commands and contributed commands rows; changelog 2.1.346: "picking a built-in command such as `/login` in the `/` menu running a skill" | in |
| **R14** | A contributed command's front matter is read as the reference reads it for the menu: one parse, a retry with quoted values and tabs replaced, an empty front matter when both fail, only top-level keys, and the recorded handling of empty, duplicate, commented and folded descriptions. | chunk-vat4xdyc.js: "Failed to parse YAML frontmatter${p}: ${m}"; research/register.md, the nested and indented front matter row and the YAML descriptions row | in |
| **R15** | A plugin's commands and skills are listed as `(<plugin>) <description>` among the bundled prompt commands, and its agents join the @ list. | chunk-7efwbsvy.js: "No commands match "${Hr}""; research/register.md, the plugin command, skill and agent row | in |
| **R16** | An approved tool server's prompts are listed as `/<server>:<prompt> (MCP)` with their arguments, and Tab completes `/mcp__<server>__<prompt> ` with the argument hint. | chunk-bh762e2f.js: "type:"prompt",name:"mcp__"+Un(e.name)+"__"+M.name"; chunk-7efwbsvy.js: "U.isMcp?cg(Ls(U)," (MCP)"):Ls(U)"; research/register.md, the workspace MCP server rows | in |
| **R17** | `/help` opens a panel with the General, Commands and Custom commands tabs; Left and Right move between them and wrap; the Commands list has its search row; Esc closes it with the composer empty and focused, writes one history line, and in the classic renderer prints `Help dialog dismissed`. | chunk-fzk5qmt5.js: "t("Help dialog dismissed",{display:"system"})"; chunk-fzk5qmt5.js: "title:"Browse custom commands",emptyMessage:"No custom commands yet"" | in |
| **R18** | In the classic renderer the menu and the @ list open below the composer, take half the screen's rows (at least 6, at most 3 fewer than the screen) with an indicator row, keep the recorded window rule, leave out `/scroll-speed`, and wrap only the selected entry's description; the help panel and submissions follow the recordings at 80x24. | chunk-7efwbsvy.js: "No commands match "${Hr}""; research/register.md, the classic renderer and classic list rows | in |
| **R19** | An open list or no-match row is drawn over the transcript, hiding the rows it covers and the row above, without moving the transcript. | chunk-7efwbsvy.js: "No commands match "${Hr}""; research/register.md, the transcript under an open list row | in |
| **R20** | `@` at the start of the draft or after whitespace opens the mention list: a bare `@` lists the top level from disk and then the agents, a query lists matching files before agents, at most 15 rows, with the recorded description columns at every recorded size, and no request. | chunk-7efwbsvy.js: "${Se.agentType} (agent)"; research/register.md, the @ mention, @ list at 80x24 and narrow sizes rows | in |
| **R21** | The @ file index follows the reference: in a git repository `git ls-files` with untracked files and ignored files not offered for a query, outside git the ripgrep listing with ignored files offered, `.ignore` and `.rgignore` applied, `respectGitignore` honoured, paths relative to the launch folder, and the recorded order of tied matches. A symlink that leads outside the project is listed. A submitted mention of one whose target looks like a key or another secret is not attached unless a `Read` rule allows the target (f07/R24). The index is read again when it is used 5 seconds after the last reading or after the git index changed. | chunk-bvx2hrjb.js: "s=[".ignore",".rgignore"]"; chunk-w5hzhzjk.js: "respectGitignore:()=>M().optional().describe("Whether file picker should respect .gitignore files"; chunk-bvx2hrjb.js: "var se=5000,oe=1000"; changelog 2.1.354: "leave out some symlinks that lead outside the project" | in |
| **R22** | In the mention list, Tab writes the longest common prefix when it is longer than the query and keeps the list open, and otherwise writes the suggestion whole with one space and closes it; Enter writes the selection; Enter with nothing selected submits the draft; Esc closes the list and keeps the draft; Backspace widens the query and closes the list with the `@`. | chunk-7efwbsvy.js: "${Se.agentType} (agent)"; research/register.md, the @ list keys and folder suggestions rows | in |
| **R23** | While a file list is open, a second part typed or pasted in one write keeps the search on the token at the cursor, with the recorded separators; with no list open, a search starts only at an `@` at the start of the draft or after whitespace. | chunk-7efwbsvy.js: "${Se.agentType} (agent)"; research/register.md, the open @ list's word rule row | in |
| **R24** | A chosen suggestion is inserted in the recorded form: a folder with its trailing separator, a path with spaces as `@"<path>"`, an agent as `@"<name> (agent)"` and a tool server resource as `@<server>:<uri>`, each followed by one space. | chunk-7efwbsvy.js: "function JRe(h,U){if(h.includes(" "))"; chunk-7efwbsvy.js: "${Se.agentType} (agent)"; research/register.md, the submitted @ mention breadth and agent mentions rows | in |
| **R25** | The @ list shows user, project, built-in and plugin agents together in case-insensitive order, the project agent winning a name clash, descriptions cut to 60 cells, the loaded agent files' absolute paths for a query, and a file without both `name` and `description` only as a file. | chunk-7efwbsvy.js: "${Se.agentType} (agent)"; research/register.md, the agents in @ mentions and run-directory dependence rows | in |
| **R26** | An approved tool server's resources appear in the @ list as `◇ <server>:<uri>`, its resource templates are listed at the first `@`, and nothing is read before submit. | chunk-bh762e2f.js: "type:"prompt",name:"mcp__"+Un(e.name)+"__"+M.name"; research/register.md, the workspace MCP server rows | in |
| **R27** | The `fileSuggestion` setting replaces the built-in file index with a command's output for @ suggestions, and the command does not run in a folder nobody trusted. | chunk-w5hzhzjk.js: "fileSuggestion:()=>u({type:x("command"),command:n()}).optional().describe("Custom file suggestion configuration for @ mentions")"; chunk-apeq4vjx.js: "Skipping the fileSuggestion command: nobody vouched for this folder." | in |
| **R28** | The aliases of the two built-in commands that the reference registers but disables with `isEnabled:()=>!1`: `/breaks`, `/break-reminder` and `/downtime` of `/wellbeing`, and `/memory-pause` and `/toggle-memory` of `/pause-memory`. No user or script can reach them (product-parity/D46). | chunk-apeq4vjx.js: "name:"wellbeing",aliases:["breaks","break-reminder","downtime"]"; chunk-apeq4vjx.js: "name:"pause-memory",aliases:["memory-pause","toggle-memory"]" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |
| **R29** | At the start of the draft `@` also lists teammates, named sub-agents and other Sessions, and `@<teammate> <text>` goes to that teammate's mailbox with the notice `Sent to @<name>` and without a Turn. | chunk-7efwbsvy.js: "description:"send message""; chunk-7efwbsvy.js: "text:`Sent to @${U.recipientName}`" | in |
| **R30** | While `/resume <text>` is typed, the composer lists up to ten Sessions whose title matches, and Enter on one opens it. | chunk-7efwbsvy.js: "id:`resume-title-${el}`"; chunk-7efwbsvy.js: "D1e(oi,{limit:10" | in |
| **R31** | Tab after the start of a command name inside a prompt completes the command that matches, built-in commands included, or the one picked from a list of several; the fullscreen renderer opens that list while the name is typed, and the classic renderer shows the rest of the first name and opens the list on Tab (D12). | chunk-7efwbsvy.js: "suggestionType:"mid-command""; chunk-7efwbsvy.js: "function iN(h,U){if(!h.includes("/",1))return null" | in |
| **R32** | A command that takes a path (`/add-dir`, `/cd`, `/export`) takes it also in quotes, as a terminal writes a dragged-in file. | changelog 2.1.339: "Fixed `/add-dir`, `/cd` and `/export` not accepting a quoted or dragged-in path" | in |
| **R33** | With a connected tool server whose name contains `slack`, `#` and a query list its channels from the tool `slack_search_channels`. | chunk-7efwbsvy.js: "U.type==="connected"&&U.name.includes("slack")"; chunk-7efwbsvy.js: "var dZ="slack_search_channels"" | in |
| **R34** | A submitted prompt that names an agent type, as `@"<name> (agent)"` or `@agent-<name>`, also before a period or a comma, tells the Model that the user asked for that agent. | chunk-apeq4vjx.js: "{type:"agent_mention",agentType:v.agentType}"; `tests/fixtures/discovery/agent-and-resource-mentions-120x40.json` (`mention.agent`); changelog 2.1.339: "`@agent-name` mentions being ignored when a period follows" | in |

Acceptance examples:

- R1: Given an empty composer at 120x40 with built-in commands only, when `/` is typed, then the menu opens in five rows above the composer with the first entry selected, as `tests/fixtures/discovery/slash-menu-120x40.json` records, and no request is sent.
- R5: Given an empty composer, when `/qui` is typed, then the entry shows as `/exit (quit)`, and Tab writes `/quit `.
- R7: Given `/hepl` submitted, when Enter is pressed, then the transcript shows `Unknown command: /hepl. Did you mean /help?`, and no Turn starts.
- R8: Given a lone `/` submitted, when Enter is pressed, then the row `Commands are in the form /command [args]` is added and the mock Provider receives no request (ADR 0007).
- R11: Given a plugin's prompt command selected in the menu, when the plugin is disabled before Enter, then the command is refused and does not run.
- R22: Given `@alp` with `alpine\`, `alpha.txt` and `alpine\one.txt` listed and nothing selected, when Tab is pressed, then the draft becomes `@alpine\` and the list stays open.

Notes on the rows:

- R4 and R5 own the completion and the alias; what each command does when it runs belongs to the family of its subject.
- R12 to R15 own how contributed commands are listed and chosen. Loading skills, plugins and their files, and what a contributed command sends when it runs, belong to F10; running a tool server's prompt (`prompts/get`) belongs to F11.
- R20 to R26 own the list and the insertion. What a submitted mention sends (the Read, Bash or resource read and the request) is F07's subject.
- The `history.jsonl` line a command leaves is prompt history, F06's subject; R5 and R7 only require that the alias and the typed arguments reach it as typed.
- The keybinding actions of the selectors (`autocomplete:accept`, `autocomplete:dismiss`, `autocomplete:next`, `autocomplete:previous`, `help:dismiss`) are F02's items (D4); R6, R17 and R22 own what the keys do in the selectors.

## Current state

The survey of 2026-12-17 traced 61 capabilities over F02 and F03 (notes in the run's research folder of the main checkout, `ref-f02-f03.md` and its detail file). For F03, on the branch docs/rewrite-specs:

- The menu, the filter, Tab, aliases, the unknown and hidden command notices, `--disable-slash-commands` and the @ list are built and compared at AS2 in `apps/cli/tests/terminal_discovery.rs`, with unit tests in `crates/ryuzi-engine/src/domain/command.rs`, `crates/ryuzi-engine/src/domain/mention.rs`, `apps/cli/src/adapters/input/tui/menu.rs` and `apps/cli/src/adapters/input/tui/composer.rs`.
- Many wave 8 and wave 9 fixtures under `tests/fixtures/discovery/` are not yet compared by a test (the gaps in `ledger.md` name them).
- Ryuzi lists no tool server prompt as a command and no tool server resource in the @ list, and only knows the names of `fileSuggestion` and `respectGitignore`. Its @ list lacks the built-in agent types, and its index is read once for a folder.
- Ryuzi lists 63 built-in commands and dispatches 24 of them; Enter on the others does nothing. Each such command's effect is owned by its family.
- The verbatim register part of this family is [research/register.md](research/register.md), and the interaction contract part is [research/interaction-contract.md](research/interaction-contract.md).

## Constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- The recorded menu in the default mode holds 79 entries at 120x40: 58 built-in commands, then 21 prompt commands (`tests/fixtures/discovery/slash-menu-120x40.json`).

## Approaches considered

1. **One row per observable behaviour of the selectors, with the aliases sharing one row (chosen).** The menu, the registry rules, the help panel and the @ list each split into rows that a ticket can deliver and a fixture can prove. The surface list still names every alias.
2. One row per listed command. Rejected: a command's listing is one rule of the registry, and its effect belongs to its own family.
3. Leaving contributed commands, tool server prompts and agents in the @ list to F10, F11 and F12. Rejected: how a choice is discovered and chosen is F03's subject, and F03 comes first in family order (product-parity R6).

## Design

### Ownership in this family

- F03's slash commands are `/help` and the computed tool server prompt command `/mcp__<server>__<prompt>`. Every other slash command belongs to the family of its effect; F03 owns how it is listed, filtered, completed and refused.
- The aliases of the built-in command descriptors are F03 items of kind `other`, written with their slash (D3). The aliases of bundled prompt commands (such as `checkup` of `/doctor`) belong with those commands to their families. The aliases of a command that the reference disables are withdrawn under product-parity/D46 (R28).
- F03's root option is `--disable-slash-commands`. Its setting keys are `fileSuggestion` and `respectGitignore`. `emojiCompletionEnabled` and the emoji typeahead are F02's (D5).
- The selectors' keybinding actions belong to F02 (D4), and the message subtypes (`system/commands_changed` included) to F01.
- The @ file index (git listing, ripgrep listing, ignore files) is F03's, because it decides what the selector offers. The file contents a submitted mention attaches are F07's.

### Files of the family

- `spec.md`: this file. It changes only when the reference or a decision changes.
- [ledger.md](ledger.md): one row per `in` requirement, with its state, proof or gap and ticket.
- [research/surface.md](research/surface.md): every F03 item, with its evidence and owning row, and the completeness statement.
- `research/verification.md`: the second agent's sample check (R10 of the docs-restructure-parity-audit spec), written before approval.

## Behaviour, edge cases and errors

- A listed command that Ryuzi does not run yet does nothing on Enter until its family delivers it. This is interim behaviour, not a requirement; the row of its family states the gap.
- The menu sends no request in any case. The reference's session-naming request after a lone `/` is the deviation of R8 (ADR 0007).
- A command that serves the vendor's hosted service follows ADR 0038: listed visible commands stay listed, the off-for-setup names are never listed, and running either gives Ryuzi's not-available line.
- Rows that show an absolute path depend on the run directory's path; the fixtures give them per run-directory form, and a test's outcome must not depend on the letters of its test root.

## Testing decisions

- The seam is AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.
- The registry's rules (ranking, aliases, hidden names, availability) are also pinned by unit tests at the domain seam, which the AS2 tests do not replace.
- This spec itself is checked by `spec.mjs check`, `make docs-check` and the verification sample.

## Rollout

The spec is approved through `spec.mjs approve` after the second agent's check and the owner's yes. Ticket 27 of the docs-restructure-parity-audit plan then cuts the family's tickets and fills the ticket cells of the ledger. Backing out: nothing outside this folder depends on it before ticket 27.

## Decision log

| # | Decision | Options | Recommended | Decided by |
|---|---|---|---|---|
| D1 | F03 owns how every command is listed, filtered, completed and refused; the effect of each command belongs to the family of its subject | registry only; each command's family lists its own menu row | registry only | agent's call |
| D2 | What a submitted @ mention sends belongs to F07 (attachments and file mentions sent as context); F03 owns the list and the insertion, and the old item about it moves to F07 | F07; F03 | F07 | agent's call |
| D3 | The aliases of the built-in command descriptors are F03 items of kind `other`, written with their slash, because aliases are F03's subject and no kind of the root spec names them | `other` in F03; listed by each command's family | `other` in F03 | agent's call |
| D4 | The selectors' keybinding actions (`autocomplete:*`, `help:dismiss`) are F02's items, because keybindings and their actions are F02's subject and F02 comes first in family order | F02; F03 | F02 | agent's call |
| D5 | `emojiCompletionEnabled` and the emoji typeahead belong to F02, because the subjects of both F02 (the composer and the draft) and F03 (the menu and the @ selector) name the typeahead, and F02 comes first in family order (product-parity/D24); the F02 draft lists it | F02; F03 | F02 | agent's call |
| D6 | Contributed commands, plugin commands, tool server prompts and agents are listed under F03's rows, because their discovery is F03's subject and F03 comes before F10, F11 and F12 | F03; the contribution's family | F03 | agent's call |
| D7 | Tool server prompts in the menu (R16) and resources in the @ list (R26) are `in`, because they work with a local tool server and need no hosted service | in; deferred | in | agent's call |
| D8 | R27 leaves out the debug line that the reference writes when it skips the command, because f09/R40 owns the debug log and is deferred; the quote of R27 stays, as it proves the skip | leave it out; keep it here | leave it out | agent's call |
| D9 | R29 to R31, R33 and R34 name five capabilities of 2.1.337 that no row held: messages to a teammate, titles after `/resume`, a command inside a prompt, the channels of a Slack tool server, and what a submitted agent mention adds. The last one belongs here and not to F07, because mentions are F03's subject and F03 comes first (product-parity/D24); it narrows D2 to files, folders and resources | rows in F03; rows in F07 and F12 | rows in F03 | agent's call |
| D10 | R1, R13, R21 and R32 follow the changelog of 2.1.339 to 2.1.354 (product-parity/D50): names in any script, the built-in entry picked beside a skill, symlinks that leave the project, and quoted paths | follow the changelog; keep 2.1.337 | follow the changelog | agent's call |
| D11 | The comparisons of the menu leave out `/claude-api`, which Ryuzi does not ship by the owner's ruling of 2027-01-01, and every other bundled skill until F10 has built it ([ADR 0109](../../adr/0109-ship-the-bundled-skills-that-do-not-need-the-vendor.md)). R1 and R2 do not deviate by this: the menu lists the commands that are available, and which skills are shipped is F10's subject | leave them out; a deviation of R1 and R2 | leave them out | agent's call |
| D12 | R31 follows the recording of 2.1.358 (`tests/fixtures/discovery/command-in-a-prompt-120x40.json`): a name inside a prompt completes to every command of the menu, and the two renderers show the matches differently. The row had named skills and prompt commands only, and Tab alone | follow the recording; skills and prompt commands on Tab only | follow the recording | agent's call, 2027-01-02 |

## Left to the builder

- The wording of the gaps in `ledger.md`.
- How the family's tickets group the rows (ticket 27).

## Out of scope

- The effect of each listed command: the family of its subject.
- What a submitted mention sends: F07.
- Loading skills, plugins and their files, and running a contributed command: F10. Running a tool server prompt or reading a resource: F11.
- The session files and the warm-up marketplace record that the discovery fixtures observe: F06 and F10.
- Ryuzi-only commands (`/connect`, Combos in `/model`): F04.
- The emoji typeahead and `emojiCompletionEnabled`: F02 (D5).

## Open questions

None.

## Links

- Root spec: [product-parity](../2026-12-17-product-parity/spec.md)
- Ledger: [ledger.md](ledger.md); surface list: [research/surface.md](research/surface.md)
- Register part: [research/register.md](research/register.md); interaction contract part: [research/interaction-contract.md](research/interaction-contract.md)
- ADRs: [0007](../../adr/0007-no-model-request-before-a-submitted-prompt.md), [0032](../../adr/0032-close-p04s-m1-scope-in-the-default-renderer.md), [0038](../../adr/0038-keep-hidden-commands-hidden-and-report-hosted-ones-unavailable.md), [0046](../../adr/0046-keep-the-comparators-extension-vocabulary-under-ryuzis-names.md), [0047](../../adr/0047-keep-fuzzy-rs-with-its-provenance-note.md), [0109](../../adr/0109-ship-the-bundled-skills-that-do-not-need-the-vendor.md)
