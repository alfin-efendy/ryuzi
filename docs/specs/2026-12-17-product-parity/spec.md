---
title: "Product parity: the rules every family spec of Ryuzi follows"
spec_id: product-parity
status: approved
size: standard
created: 2026-12-17
approved: "2027-01-01 by alfin-efendy"
approved_digest: "sha256:904e4ef03f8a782393c741b5afdbb5704b8d494f9e9f85de25e0c27dc06c63b1"
language: id
published: []
tickets: ""
tracker: ""
tracker_epic: ""
---

# Product parity: the rules every family spec of Ryuzi follows

## Summary

Ryuzi is a 1:1 rewrite of the observable behaviour of Claude Code 2.1.358, the reference. The code of that version cannot be read, so 2.1.337 stays the version that is read, and its recordings stay proof of everything the vendor's changelog does not touch (D50). Ryuzi's only intended difference is Provider access that is agnostic across Claude, Codex, Antigravity and OpenCode, under Ryuzi's own identity. This root spec holds the rules that the fifteen family specs (F01 to F15) follow: the parity rule, the scope values and the first-release scope baseline, the family order, the formats of the requirement row, the ledger, the surface list and the index, the citation forms, the reference extraction method, the check command, the ledger update rule and the allowlist of old ids. It also carries the product rules of the old whole-product spec and product design, which the family specs build on. Agents are its main readers.

## Intent and success

The owner's words on 2026-12-17: "tetap fokus kita rewrite claude code 1:1 dengan perbedaan hanya di provider yang agnostic". And, on the documentation: the rewrite of the reference "harus nya 1:1 dengan pengecualian bagian provider yang agnostic ke claude, codex, antigravity, dan opencode".

The product problem, from the old whole-product spec: a developer wants to use the same workspace assistant interactively, through a pipe, or from a connected client. A script depends on the bytes and status it observes; a person depends on focus, incremental output, visible effects and what survives a restart. A working chat loop alone meets neither contract. So Ryuzi ships one independently installed executable with a terminal interface and non-interactive adapters over the same application rules, preserves observable public behaviour under the conditions in which it is available, and owns its identity, profile and assets. Multi-provider login adds access; it does not choose a destination for an existing conversation. A capability that needs a real peer, account or backend cannot be certified with a placeholder.

An agent that reads only this file can place any reference item: which family owns it, how its requirement row and its surface row are written, which scope value applies, and where its state is kept.

- **SC1** Given a reference item that the agent has not seen, such as a setting key or a slash command, the agent states from this file alone the family that owns it, the shape of its requirement row and of its surface row, and its scope value with the source the scope cites.
- **SC2** `make docs-check` exits 0 on every family spec written under these rules, with this file's allowlist applied.

## Goals, non-goals, anti-goals

- Goal: one set of rules, so that the fifteen family specs trace each reference capability the same way, from requirement to scope, state, proof and ticket.
- Goal: rules that a script can check, so that the documents cannot drift from the code without a failing check.
- Non-goal: listing the requirements of a family. Each family spec does that.
- Non-goal: closing a parity gap, or measuring again what the changelog does not touch (D50).
- Anti-goal: a state of a capability that lives only in a check box or a comment. The state lives in a ledger row with its proof.
- Anti-goal: a rule here that restates an ADR in new words. A rule cites the ADR.

## Requirements

### Parity and scope

- **R1** Every capability of the reference that a user or a script can observe is one requirement of exactly one family spec, or is covered by a withdrawn `not-copied` row with its reason. Ryuzi reproduces each requirement whose scope is `in` 1:1. The only intended differences are Provider-agnostic access and Ryuzi's own identity (D1, D2).
- **R2** Each requirement row carries one scope value of Constraints. An `in` row whose behaviour Ryuzi builds differently from the reference is written `in; Deviates: ADR NNNN`. A `deferred` row names a phase of Constraints. A `not-copied` row cites an ADR or a decision row of this spec. An `own` row cites the ADR that allows the behaviour, which exists only for Provider-agnostic access.
- **R3** The first-release scope baseline is the set of owner rulings of 2026-12-16, recorded as D6 to D21. A family spec writes a capability that a ruling defers or leaves out of the first release as `deferred: <phase>`, citing the ruling's decision row, and not as `not-copied`.
- **R4** A capability that depends on a host, or on the hosted services of the reference's vendor, and that a later Ryuzi server or web app can serve, has the scope `deferred: server and web-app phase` (D5).

### Families

- **R5** The families are F01 to F15, in that order, with the spec_ids and subjects of the table "The families" under Design. The family order is the order in which their stories are read when ownership is decided.
- **R6** A capability belongs to the family whose story it serves first, in family order, by the subject table under Design (D24, D25). Another family cites it as `fNN/R<n>` and does not repeat the row.
  - Given the Bash tool's timeout is described in F08, when F05 needs it, then F05 cites `f08/R<n>`.
  - Given a setting key whose only effect is the order of the status line's parts, when an agent places it, then it belongs to F02, because the status line is F02's subject.

### Formats

- **R7** A family spec lists its requirements in a table under `## Requirements`, in the requirement row format under Design. Each row names one observable capability, its reference evidence and its scope.
- **R8** A family's `ledger.md` has one row per requirement whose scope is `in` or `own`, in the ledger format under Design, with the states and proof forms of Constraints.
- **R9** A family's `research/surface.md` lists every item that the extraction method returns for the family, in the surface row format under Design, and ends with a completeness statement: what was searched, and what was not reached.
- **R10** The index `index.md` in this folder is generated by `make docs-index` in the index format under Design, and is never edited by hand.
- **R11** Every citation in a spec, a ledger, a surface list or a ticket uses the citation forms of Constraints.

### Method, checks and upkeep

- **R12** Every surface list is produced by the extraction method under Design, so that another agent can run the same searches again and get the same items.
- **R13** `make docs-check` runs the checks 2 to 7 under Design, offline, changes no file, and exits 0 only when every check passes. It prints one failure per line, starting with the file's repository path and line.
- **R14** A change that lands a behaviour updates the state and proof of its rows in the family's `ledger.md`. The same change runs `make docs-index` and commits the new `index.md`. `AGENTS.md` states the same rule.
- **R15** No tracked text file holds an old ticket id or an old documentation path, except where a row of the allowlist under Design permits it.

### Proof

- **R16** The proofs of a family's ledger are taken at the six acceptance seams AS1 to AS6 under Testing decisions. A ledger row's proof is at the highest seam that can tell the wrong behaviour from the right one.
- **R17** The milestones M0 to M7 under Design are an order of work. No milestone holds back a ticket whose own prerequisites are met.

## Current state

On 2026-12-17 the plans live in an old whole-product acceptance spec (untracked), the product design, the delivery map, the roadmap, the compatibility register and the interaction contract. The delivery map records M1 as complete and M2 to M7 as in progress. Its own audit of 2026-12-17 counts 208 feature rows, with 68 done, 92 partial and 48 not started, not verified row by row. The survey of the docs-restructure-parity-audit spec traced 484 capabilities of the reference: 173 covered, 106 partial, 75 in the register only, 79 missing everywhere, 23 deferred, 22 vendor-specific and 6 not applicable. Its notes are uncommitted, in the run's research folder of the main checkout.

These items of the delivery map are open and are not behaviour, so no requirement row depends on them:

- the redaction of earlier evidence captures that hold host or account names, and a `__pycache__` folder in one capture;
- the wording of earlier records of the multi-provider routing work (an ADR 0018 sentence, the citation of ADR 0019 and ADR 0031, the error placement and the word "serves" in ADR 0036).

Every other open behaviour decision of the delivery map is answered by D3: it is measured against the reference and delivered with its ticket. Until the measurement is recorded, its ledger row stays `unmeasured` or `measured`, and its gap names what it waits for (D37).

## Constraints

- Language of every document: English, as `CONTRIBUTING.md` requires. The front matter key `language` names the language to talk to the owner in, which is `id` in every spec.
- Spec folders: `docs/specs/<YYYY-MM-DD>-<spec_id>/`, dated on the day each folder is created.
- spec_ids: `docs-restructure-parity-audit` (this spec), `product-parity` (root), `f01-cli-and-print`, `f02-terminal-interaction`, `f03-command-and-mention-discovery`, `f04-provider-access-and-models`, `f05-turns-and-streaming`, `f06-sessions-and-history`, `f07-context-and-memory`, `f08-actions-and-tools`, `f09-settings-and-policy`, `f10-extensions-and-hooks`, `f11-peer-and-control-protocols`, `f12-background-and-delegated-work`, `f13-host-handoff`, `f14-hosted-capabilities`, `f15-distribution-and-support`.
- Scope values in `spec.md`:
  - `in`: built 1:1. With a deviation: `in; Deviates: ADR NNNN`.
  - `deferred: <phase>`. The host phase is written `deferred: server and web-app phase`.
  - `not-copied`, written as `Withdrawn (<YYYY-MM-DD>: not-copied: <reason>, <source>)`. The reason is one of `vendor-hosted`, `identity` or `not applicable`. The source is `ADR NNNN` or a decision row of the root spec.
  - `own: ADR NNNN`, for behaviour that exists only for Provider-agnostic access.
- Phases of `deferred: <phase>` (D22): `server and web-app phase`, `further platforms phase`, `after the first release`.
- Ledger row: `| R<n> | <state> | <proof or gap> | <ticket or —> |`. The states:
  - `delivered`: Ryuzi has the capability, and a proof shows it.
  - `partial`: Ryuzi has part of it. The row states the gap.
  - `measured`: a fixture or an evidence folder records the reference's behaviour, and Ryuzi does not have it yet.
  - `unmeasured`: nothing records the reference's behaviour, and Ryuzi does not have it.
- Proof forms: `<test file>::<test function>`, `<fixture path>` or `evidence <id>`, where the id names a folder under the reference's `evidence\` folder. Several proofs are separated by `; `. A proof whose evidence folder is missing on the day the row is written carries ` (evidence missing)`. The writer of the row sets the marker, and no check reads the evidence folder.
- Reference evidence form: `<chunk file name>: "<quote of at most 15 words>"`, for the code of 2.1.337. For 2.1.358 the form is `<source> <version>: "<quote of at most 15 words>"`, where the source is `changelog`, `strings` or `sdk-tools.d.ts`, and the version of a changelog quote is the one its entry stands under.
- Surface item kinds: `option`, `subcommand`, `slash-command`, `keybinding-action`, `setting-key`, `env-var`, `hook-event`, `tool`, `tool-input-key`, `message-subtype`, `control-subtype`, `other`.
- Citation forms: a requirement in a family spec is `fNN/R<n>`. A decision row of the root spec is `product-parity/D<n>`. A ticket is `<spec_id>/<NN>`, as `to-ticket` names it.
- A repository path is a text in backticks, or a Markdown link target, that starts with a top-level entry of the repository. The top-level entries are those `git ls-files` lists, such as `apps/cli/src/` and `crates/ryuzi-engine/src/`, `apps/cli/tests/`, `tests/fixtures/`, `docs/`, `tools/` or `Cargo.toml`. A text holding `<`, `*` or `...` is not a path. A relative link target is resolved from its file's folder, and an anchor after `#` is not checked.
- Old-id pattern for the check: `\b(C(0[1-9]|1[0-5])|P(0[1-9]|[1-5][0-9]|60))\b`, case-sensitive.
- Old documentation paths for the check: the three texts that R17 of the docs-restructure-parity-audit spec lists (the old ticket archive, the old plans folder under `docs/` and the old agents folder under `docs/`), each with its trailing `/`. Check 6 reports a line when it holds one of the three texts as written, or one of them with every `/` replaced by `\`, case-sensitive; and when a Markdown link target or a backticked relative path of the line, resolved from its file's folder against the repository root (a leading `./` or `../` is resolved, an anchor after `#` is cut), starts with one of the three texts. The three texts are the only match texts: a bare folder name without the `/` is not an old path. The word "plans" where it means plan mode is never an old path.
- The reference: Claude Code 2.1.358, outside the repository. What can be read of it is the changelog, the strings of its executable and `sdk-tools.d.ts` of its package. The code is read from the reference build 2.1.337, with its extracted modules in `modules\` and its evidence folders in `evidence\` (D50, [ADR 0103](../../adr/0103-follow-2-1-358-and-read-the-code-of-2-1-337.md)). "The pinned reference build" in a spec or a ticket is the executable of 2.1.358 for every recording made from 2027-01-01 on. The reference binary is never run by the extraction method.
- Verification sample: at least 20 rows per family, or all rows when there are fewer.
- A family spec is approved through `spec.mjs approve` only, after the owner's yes to that file.

## Approaches considered

1. **One root spec with the shared rules, and one spec per family (chosen).** The rules are written once, and the families are traced and approved one at a time. A rule that changes changes one digest, the root's. This is the layout the docs-restructure-parity-audit spec chose (its D11).
2. The rules copied into each family spec. Rejected: fifteen copies drift, and a change to one rule would need fifteen new approvals.
3. The rules kept in `AGENTS.md` only. Rejected: `AGENTS.md` is an instruction file and has no digest, so a family spec could not show which version of the rules it was written under. `AGENTS.md` points here instead (R14).

## Design

### The families

The story and the distinguishing observation of each family come from the old whole-product acceptance spec. The subjects decide ownership (R6).

| Family | spec_id | Story | Distinguishing observation | Subjects it owns |
|---|---|---|---|---|
| F01 | `f01-cli-and-print` | As a script author, I can invoke a command, supply a prompt or stream, and handle success or failure without scraping a terminal. | Compare separate stdout/stderr bytes, status and EOF for valid input, a missing option value and interrupted output. Structured records contain no UI decoration. | process entry and the argument parser; root options and subcommands whose effect is the invocation itself; print mode; input and output formats; the stream-json record shapes other than the control protocol; exit status; debug output; help and version |
| F02 | `f02-terminal-interaction` | As a terminal user, I can edit multiline input, see partial replies and leave the terminal usable. | At fixed sizes, inspect draft, focus, cursor, scrollback and shell state across paste, resize, cancel and exit in each advertised view. Check accessible output separately. | the interactive screen and its renderers; the composer and the draft; keybindings and their actions; themes, the status line, the spinner and notifications; accessibility; terminal restoration at exit |
| F03 | `f03-command-and-mention-discovery` | As a user, I can discover commands and workspace mentions that are actually available to me. | Filter a selector, dismiss it, and invoke the same choice by alias or with arguments. The draft survives cancellation; unavailable or stale choices cannot execute. | the slash command menu, the command registry, aliases and arguments; the help panel; @ mentions and their selector |
| F04 | `f04-provider-access-and-models` | As a user with several Providers, I can authenticate, select a Model and decide who may receive prior turns. | The multi-provider scenario's three prompts go to Anthropic, Anthropic, then OpenAI. Login, cancelled selection and confirmation alone send no history. Test the protected credential store separately. | Providers and accounts; login and logout; credentials; Model selection and the Model picker; effort; history-transfer consent; quota and usage; Combos |
| F05 | `f05-turns-and-streaming` | As a user, I can see a Turn in progress and know whether it completed, failed or was interrupted. | Stop a stream between two chunks. Exactly one terminal outcome, no late output in the next Turn, no implicit reroute or duplicate chargeable retry. Expose unsupported options rather than claiming they took effect. An explicit `--fallback-model` and the per-model effort cap apply in print mode without a notice, as in the reference ([ADR 0034](../../adr/0034-apply-fallback-model-and-effort-cap-without-a-notice.md)). | the Turn lifecycle; streaming and partial replies; interruption; retries and errors; rate limits; thinking display; the fallback Model; turn limits and budgets |
| F06 | `f06-sessions-and-history` | As a returning user, I can find, resume, fork or export the right Session, or opt out of persistence. | Restart after an interrupted append; show the valid prefix and recovery state, not a fabricated success. A fork keeps ancestry without changing its parent. Restoring history need not restore files. | Session persistence and the journal; resume, continue, fork, rewind and export; Session names; transcript retention; prompt history |
| F07 | `f07-context-and-memory` | As a developer, I can inspect and control the context of a request. | Compare the request received for two different workspaces: only eligible instructions, sources, attachments and memory are present. Compaction affects future context, not the source files or consent. | instruction files and imports; memory; the system prompt and its options; attachments and file mentions sent as context; the environment information; compaction |
| F08 | `f08-actions-and-tools` | As the person responsible for a workspace, I can approve a particular Action, refuse it or interrupt it. | See the target before execution. Compare actual files/processes and the correlated result on approval, denial, changed arguments and cancellation. Text supplied by a tool cannot grant new authority. | the built-in tools and their inputs; permission prompts and permission modes; diffs and checkpoints; the sandbox |
| F09 | `f09-settings-and-policy` | As a user or administrator, I can tell which setting or policy applied and why. | Test conflicting sources in two workspaces, an invalid file and a restricted operation. A project preference cannot silently broaden authority. | settings files, their sources and precedence; settings errors; permission rules; managed policy; workspace trust; added directories |
| F10 | `f10-extensions-and-hooks` | As an extension user, I can discover, activate, reload and remove a contribution without sacrificing built-in commands. | Discovery alone runs nothing. A failing hook is contained; a disabled, stale or removed contribution cannot still execute. | hooks and hook events; skills; custom commands as contributions; plugins and marketplaces; output styles; agent files as contributions |
| F11 | `f11-peer-and-control-protocols` | As a client or peer author, I can negotiate capabilities, correlate requests and cancel work over the public protocol. | Compare records in each direction with a controlled peer, including malformed input and disconnect. No uncorrelated result or implicit grant. Internal events are not the public schema. | MCP clients and servers and their configuration; the stream-json control protocol and its subtypes; programmatic clients |
| F12 | `f12-background-and-delegated-work` | As a user, I can delegate within scope, leave acknowledged work running and return to it. | Detach, close the client, reach an approval, reattach after a cursor, then deny or stop. One writer, no duplicate Task, no unattended effect. Clean up only owned resources. | sub-agents and agent types; background tasks and their tools; background Sessions and their commands; teams and workflows; worktrees |
| F13 | `f13-host-handoff` | As a user with an optional host integration, I can choose the destination and tell whether the handoff happened. | Check a missing dependency, cancelled handoff and an authorized host receiving exactly the intended data. No silent clipboard, file or account transfer. | editor and desktop hosts; local terminal and clipboard integration; handing a Session to a host |
| F14 | `f14-hosted-capabilities` | As a user of a connected service, I can distinguish supported, unauthorized, quota-limited and unavailable operations. | Observe an authorized equivalent handle a non-sensitive request and a denial. Offline handling, menu visibility and fixture responses are not evidence of a working hosted service. | remotely owned Sessions; hosted review, gateway and sharing; browser, mobile and voice capabilities; organizational policy and account services of the vendor |
| F15 | `f15-distribution-and-support` | As an operator, I can install, diagnose, update and remove the application without losing unrelated data. | Test clean install, a rejected update with the old version still runnable, a redacted support report, and explicit scope for data removal on a disposable profile. | install, update and channels; the diagnosis command; import, purge and uninstall; platform certification |

Ownership in practice:

- An item belongs to the family whose subject names the behaviour the item changes. Parsing an option is F01's subject only when the option's whole effect is the invocation itself, such as `--print`, `--output-format` or `--version`. `--mcp-config` belongs to F11 and `--permission-mode` to F08.
- When the subjects of two families both name the behaviour, the item belongs to the first of them in family order (D24).
- A tool belongs to F08, except the Agent tool and the task tools (F12), the Skill tool (F10) and the tools a tool server contributes (F11).
- A setting key or an environment variable belongs to the family whose behaviour it changes. A key or variable that only switches a whole feature on or off belongs to the family of that feature. F09 owns the keys whose behaviour is settings and policy themselves.
- A group of keys or variables with one shared behaviour shares one requirement. Every key is still listed in the surface list.
- A reference item with no behaviour a user or a script can observe, such as an internal flag, is grouped with similar items of the same family under one row `Withdrawn (<YYYY-MM-DD>: not-copied: not applicable, product-parity/D23)`.
- An item that the reference registers but disables, so that no user or script can reach it (for example a slash command with `isEnabled:()=>!1`, such as `/version`), is such an item: `not-copied: not applicable` under D23 (D46).

### The requirement row

A family spec's `## Requirements` holds one table:

```markdown
| Id | Capability | Reference evidence | Scope |
|---|---|---|---|
| **R<n>** | <one capability a user or a script can observe> | <chunk file name>: "<quote of at most 15 words>" | <scope value> |
```

- The capability is one sentence. Several surface items may share it (R9).
- Several pieces of evidence are separated by `; `. A section of the family's `research/register.md` or `research/interaction-contract.md` may be cited after the reference evidence.
- The scope is one value of Constraints. A row cites a decision of this spec as `product-parity/D<n>` and an ADR as `ADR NNNN`.
- A `not-copied` row keeps its id, and its scope cell holds the whole withdrawn form, so that `spec.mjs` and `tickets.mjs` skip it.
- Acceptance examples (Given, When, Then) go in a list under the table, each naming its row.

### The ledger

`ledger.md` sits beside `spec.md`. It is never part of an approval.

```markdown
# Ledger: <family title>

Requirements: [spec.md](spec.md). Rules: product-parity R8 and R14.

| Requirement | State | Proof or gap | Ticket |
|---|---|---|---|
| R<n> | <state> | <proof or gap> | <ticket or —> |
```

- One row per requirement whose scope is `in` or `own`, in requirement order. A `deferred` or withdrawn requirement has no row.
- A proof is written in backticks in a proof form of Constraints, for example `apps/cli/tests/print.rs::<test function>`, or a fixture path, or `evidence <id>`.
- The proof or gap cell holds:
  - for `delivered`: one or more proofs;
  - for `partial`: the proofs of what exists, then `gap: <what is missing>`;
  - for `measured`: the fixture or the evidence id that records the reference's behaviour, then `gap: <what Ryuzi lacks>`;
  - for `unmeasured`: `gap: <what is missing>`.
- Write a ticket as `<spec_id>/<NN>`. For `delivered`, the ticket cell holds `—` if the family delivered the requirement before its ticket set began. Otherwise it holds the ticket that delivered it.
- For `partial`, `measured` and `unmeasured`, the cell holds the open work ticket that covers the gap when there is one. Otherwise it holds the ticket that last changed the row, and the gap names what it waits for.
- A ledger may include sections below the table for evidence cited in a row's gap.

### The surface list

`research/surface.md` holds one table and a completeness statement:

```markdown
# Surface: <family title>

| Item | Kind | Reference evidence | Requirement |
|---|---|---|---|
| <item> | <kind> | <reference evidence> | R<n> |

## Completeness

Searched: <the searches of the extraction method that were run, with their counts>.
Not reached: <what the searches did not cover>.
```

- The item is the name as the reference writes it, in backticks, in one form per kind, so that it belongs to exactly one family (D42):

  | Kind | Item form | Example |
  |---|---|---|
  | `option` | a root option: the long flag, with its short flag and aliases in the same cell after ` / `; a subcommand's option: `<subcommand path> <flag>` (D45) | `--print / -p`, `mcp serve --debug` |
  | `subcommand` | the command path from the root, separated by spaces | `mcp add` |
  | `slash-command` | the name with its slash | `/compact` |
  | `keybinding-action` | `<context>:<action>` | `Chat:submit` |
  | `setting-key` | the dotted path from the settings root | `cleanupPeriodDays`, `sandbox.network.allowedDomains` |
  | `env-var` | the name | `CLAUDE_CODE_USE_BEDROCK` |
  | `hook-event` | the event name | `PreToolUse` |
  | `tool` | the tool name | `Bash` |
  | `tool-input-key` | `<tool name>.<key>`, nested keys dotted | `Bash.description` |
  | `message-subtype` | `<type>/<subtype>` | `system/init` |
  | `control-subtype` | the subtype | `interrupt` |
  | `other` | the text as the reference writes it | `exit 2` |
- The kind is one of Constraints. The requirement is `R<n>` of the same spec, withdrawn or not.
- Rows are sorted by kind, in the order Constraints lists the kinds, then by item.
- Each item of the reference appears in exactly one family's surface list.

### The index

`make docs-index` writes `index.md` in this folder from the specs, ledgers and tickets under `docs/specs/`, and reads nothing outside the repository.

```markdown
# Product parity index

Generated by `make docs-index`. Do not edit it by hand.

## Families

| Family | Requirements | in | own | deferred | not-copied | withdrawn | delivered | partial | measured | unmeasured | Open tickets |
|---|---|---|---|---|---|---|---|---|---|---|---|

## Deviations

| Family | Requirement | ADR |
|---|---|---|

## Evidence missing

| Family | Requirement | Proof |
|---|---|---|
```

- The Families table has one row per family, in family order, named by its spec_id.
- Requirements counts every requirement of the family spec, withdrawn ones included. `in` counts `in` rows with or without `Deviates:`. `not-copied` counts withdrawn rows in the `not-copied` form, and `withdrawn` counts any other withdrawn row. The five scope columns (`in`, `own`, `deferred`, `not-copied`, `withdrawn`) add up to Requirements.
- The four state columns add up to `in` plus `own`.
- Open tickets counts every ticket of the family's ticket set, its epic and its `draft` tickets for `deferred` rows included, whose status is neither `done` nor `cancelled`.
- Deviations lists every `Deviates:` row, and Evidence missing every ledger proof that carries ` (evidence missing)`, in family order and then requirement order. An empty table is followed by the line `None.`

### The reference extraction method

Each family's surface list comes from these searches over the reference's modules. They are static: the reference binary is never run, and nothing is measured again. They read the code of 2.1.337. "How the changes up to 2.1.358 are read" below covers the rest.

How to search:

- Search the `modules/` folder of the reference build 2.1.337 with `rg -o` and a bounded pattern, such as `.{0,80}needle.{0,80}`. Minified lines can be megabytes long, so a whole line is never printed. Use `rg -c` or `rg -l` first, then narrow.
- For each hit, keep the chunk file name and a quote of at most 15 words, in the reference evidence form of Constraints.
- Find definitions, not every use: an option table, a descriptor, a schema, a name list.
- Place each item in a family by the ownership rules under "The families", and give it the requirement that owns it.

The searches, one per kind, are the commands below. Run them in Git Bash from the `modules` folder of the reference. Each prints the lines that the count rule counts. The counts are those of a run on 2026-12-18; a new run is compared against them, and a difference is reported, not hidden.

```bash
cd "$REFERENCE/modules"   # REFERENCE: the folder of the reference build 2.1.337
OPT="chunk-ht86dyvc.js chunk-sk23fbq3.js chunk-4nc4k4gj.js chunk-vvyf5z0n.js chunk-gj0z18zb.js"

# option: distinct registrations (visible and hidden); then the two option classes
rg -o -N --no-filename '\.option\("[^"]+"' $OPT | sort -u
rg -o -N --no-filename 'new (wi|ekt)\("[^"]+"' $OPT | sort -u

# subcommand: distinct registrations
rg -o -N --no-filename '\.command\("[^"]{1,60}"' . | sort -u

# slash-command: distinct names of command descriptors
rg -o -N --no-filename 'type:"(local|local-jsx|prompt)",name:"[^"]+"' . | sed -E 's/.*name:"//' | sort -u

# keybinding-action: distinct "<context>:<action>" strings
rg -o -N --no-filename '"[a-zA-Z]+:[a-zA-Z]+"' chunk-z0vtgbmd.js | sort -u

# setting-key: distinct members of the settings schema file (top-level and nested)
rg -o -N --no-filename '[a-zA-Z$]+:\(\)=>' chunk-w5hzhzjk.js | sort -u

# env-var: distinct registry names, then distinct process.env names over all modules
rg -o -N --no-filename '[A-Z][A-Z0-9_]{2,}:\(\)=>' chunk-gw03y702.js | sort -u
rg -o -N --no-filename 'process\.env\.[A-Z_][A-Z0-9_]*' . | sort -u

# hook-event: the names of the event array
rg -o -N --no-filename '"PreToolUse","PostToolUse","PostToolUseFailure"[^]]*\]' chunk-ct0ywn12.js | tr ',' '\n'

# tool: files with a tool definition, then the definitions
rg -l 'searchHint:"' .
rg -o -N 'searchHint:"' .

# message-subtype: distinct type and subtype pairs, then the result subtypes written as a variant
rg -o -N --no-filename 'type:"[a-z_]+",subtype:"[a-z_]+"' . | sort -u
rg -o -N --no-filename 'variant:\{subtype:"[a-z_]+"' . | sort -u

# control-subtype: the subtype list, then the distinct subtype names over all call sites
rg -o -N --no-filename '\["interrupt","can_use_tool"[^]]*\]' chunk-f1f52pf1.js | tr ',' '\n'
rg -o -N --no-filename 'subtype:"[a-z_]+"' . | sort -u
```

| Kind | Count rule | Count on 2026-12-18 |
|---|---|---|
| `option` | lines of the first command; lines of the second | 124; 121 |
| `subcommand` | lines | 77 |
| `slash-command` | lines | 101 |
| `keybinding-action` | lines | 178 |
| `setting-key` | lines (nested members included; the top-level keys are chosen by reading the schema object that starts at `.describe("JSON Schema reference for Claude Code settings")`) | 237 |
| `env-var` | lines of the first command; lines of the second | 1427; 390 |
| `hook-event` | lines | 35 |
| `tool` | lines of the first command (files); lines of the second (definitions) | 52; 93 |
| `message-subtype` | lines of the first command; lines of the second. The items are the union as `<type>/<subtype>`, the second command's lines as `result/<subtype>`, counted once | 83; 5; 87 items (82 `system` and 5 `result`) |
| `control-subtype` | lines of the first command; lines of the second. The names of the second that belong to no message subtype, that is, its names minus the `<subtype>` part of the 87 message-subtype items, are the call-site control subtypes | 111; 177, of which 90 remain after removing the 87 |

Three kinds are read, not searched, and a family spec records the files it read in its completeness statement:

- `tool-input-key`: the input schema of each tool definition, in the files that the `tool` search lists (agent's call, D43). The result is cross-checked with the `toolDefinitions` recorded in `tests/fixtures/`.
- `other`: dialog and message strings, exit codes (`process.exit(`), protocol message types, and file names the reference reads or writes, that no kind above covers, in the chunk named by the hit.
- A slash-command descriptor whose `name` follows other fields is found by reading the files that `rg -l 'type:"(local|local-jsx|prompt)"' .` lists; it is not in the count above.

The completeness statement of each surface list names the searches that were run with their counts, and what was not reached. A search with no hit for the family is named too.

A name that the searches print, or that a family's boundary notes name, and that is no product item (a variable of the operating system, the shell, another program, a bundled library or the reference's own tests, or a false hit of a search) is listed once, with its reason, in the table of [research/not-product-items.md](research/not-product-items.md), and in no surface list (D47). Message subtypes are also searched in their schema form, `type:x("<type>"),subtype:x("<subtype>")`, which the search above does not print.

How the changes up to 2.1.358 are read (D50):

- Each changelog entry after 2.1.337 is read against the specs, the ledgers and the open tickets of its family, by the ownership rules above. It gets one of these results: no effect; a fault to check Ryuzi for; a change of an open ticket; a change of a delivered behaviour; a change of a requirement; a new requirement; a withdrawal.
- The names of the settings, the variables, the slash commands and the tools are searched in the strings of the two executables with `rg -a -o` and a bounded pattern. A name that only 2.1.358 has is a new item of its family. A name that only 2.1.337 has is checked with a run of 2.1.358 before its requirement is withdrawn.
- A new item gets its surface row with the evidence form of 2.1.358. The counts of the table above stay those of 2.1.337.
- The result is a requirement row, a ledger gap or a ticket, never a list beside them.

### Product rules

These rules come from the old whole-product acceptance spec and the product design. The family specs build on them. Where an ADR has decided a detail, the ADR wins.

#### Contract and limits

| Rule | Consequence |
|---|---|
| Match behaviour visible to users and scripts. | Compare commands, key sequences, terminal cells, state changes, side effects, output streams and exit status. Internal storage and rendering technology need not mirror the reference. |
| Own the application identity. | Ship one `ryuzi` executable, original UI assets, an independent profile and project-owned fixtures. `AGENTS.md` is the only project instruction file name. Never depend on another installation or read its profile implicitly. |
| Multi-provider access is the functional exception. | Provider access is opened from `/connect`, with `/login` as its alias, and `/model` selects a provider-qualified Model ([ADR 0061](../../adr/0061-open-provider-access-and-model-selection-from-two-commands.md)). Connecting a Provider is not consent to send it a conversation. |
| Windows Terminal is the first baseline. | Linux and macOS need their own terminal, shell, credential and process-lifecycle checks. A cross-platform build is not a parity result. Until the Windows Terminal certification, AS2 comparisons run on the inbox console host, an accepted harness limitation ([ADR 0001](../../adr/0001-parity-contract.md)). D51 says what the certification runs on. |
| External capabilities must be real. | An installed extension, an available Model, an authorized account and a reachable backend are different conditions. Never show a simulated success or borrow another application's identity to satisfy a contract. |

The accepted ADRs take precedence over these rules. Exact keybindings, public schemas, settings precedence, gated command visibility and exit codes are measured where they are not yet measured. A rule here says where such a fact belongs and how it is tested; it does not turn an unmeasured behaviour into a fact.

A product-identity difference and an explicit data import or export are in scope. Sharing another application's private profile, credentials or assets is not. No unverified platform or conditional descriptor is a release claim.

#### Architecture

Domain-driven design groups rules by what changes together. Layers set the direction of dependencies, and ports and adapters isolate terminal, operating-system, persistence and Provider input and output. There is one executable. Foreground work can run in the UI process; an explicitly detached Session needs an owner that can outlive that process.

```text
             CLI / print / programmatic input      Ratatui input + view
                            \                         /
                             application use cases
                          commands -> domain -> events
                                 |         |
                     application-owned     pure decisions:
                         I/O ports         Session, routing, policy
                             ^
             provider, store, workspace, tool, extension and OS adapters

main.rs chooses adapters, connects ports, and owns process shutdown.
```

| Layer | Responsibility | Must not own |
|---|---|---|
| `crates/ryuzi-engine/src/domain/` | Session transitions, Model identity, Turn state, history-sharing decisions, workspace and Action policy | terminal keys, HTTP, storage paths, vendor response types |
| `crates/ryuzi-engine/src/application/` | open or resume a Session; connect a Provider; select a Model; submit or interrupt a Turn; authorize Actions; manage Tasks; effect ordering and port interfaces | drawing a screen, reading process-global credentials, building platform adapters |
| `apps/cli/src/adapters/input/` | the CLI parser and output codecs, the Ratatui input, focus and render loop, programmatic protocol decoding | choosing a fallback Provider, permission policy, editing persisted history directly |
| `crates/ryuzi-engine/src/adapters/output/` | Provider protocols, protected credentials, the Session journal, filesystem and process operations, extension transports, platform integrations | changing the Active Model or widening an authorized scope |
| `apps/cli/src/main.rs` | load a profile, assemble live adapters, select the interactive or non-interactive mode, shut down cleanly | domain decisions, test Providers offered to users |

A keypress, a structured input record and a slash command can request the same use case. Their presentation may differ. A widget never has its own implementation of login, tool approval or history transfer. The input mode changes the presentation, not the permission to act.

#### Domain ownership and invariants

The terms follow `GLOSSARY.md`.

| Owner | Data and decisions |
|---|---|
| Workspace | working root, allowed extra roots, effective instructions, settings origins and trust state. Discovering a file is not permission to run it. |
| Session | stable identity, workspace reference, ordered Conversation History, optional Active Model and history-transfer state. A fork is an independent continuation; resume restores the chosen Session, not the last screen. |
| Model access | a Model is addressed by `(Provider ID, Model ID)`, and the ID supplied by the Provider or the user is kept unchanged. A credential, a catalog entry, a Default Model and an Active Model are not interchangeable. |
| Turn | one submitted prompt and its ordered reply and tool activity. Its destination is pinned when it is submitted. Deltas are parts of a reply, not separate turns. Completion, interruption and failure are distinct outcomes. |
| Action and permission | a tool request records its origin, target, arguments and scope. An approval applies to the Action presented; a changed target or argument needs another decision. |
| Task | a foreground, background or delegated activity with its owning Session, limited capabilities, status, output cursor and cancellation handle. Task output is not Conversation History by itself. |
| Extension catalog | descriptions, origin, availability and capabilities of commands, skills, hooks, tools and integrations. Registration is separate from activation and execution. |

Foreground cancellation, observer disconnection and stopping a Task are distinct. Exclusive writer handoff, and an Action started with no durable result (outcome unknown, never replayed), follow [ADR 0010](../../adr/0010-credentials-rejected-prompts-headless-consent-and-journal.md).

#### Routing, access and consent

Subscription login and OpenCode Free follow [ADR 0014](../../adr/0014-providers-and-subscription-login.md). Live proof uses OpenCode Free with a Model chosen from the free catalog at run time ([ADR 0080](../../adr/0080-run-live-proof-on-opencode-free.md)). The Provider identity rules of ADR 0017 still apply. Account flows (challenge, cancellation, refresh) are offered only through authorized, working integrations. Login and catalog discovery carry no Session content. Model IDs come from the catalog or the user's configuration, not the binary.

| State or event | Selection and allowed effect |
|---|---|
| Login with a usable Active Model | Keep it, even if the new Provider has a Default Model. |
| Login without an Active Model, empty Conversation History | Select the new Provider's available Default Model; otherwise leave the selection unset and offer `/model`. |
| Login while a launch-configured Model has no access, empty Conversation History | Keep it if the Provider just logged in to serves it; otherwise select that Provider's Default Model with one notice naming both Models, or, without a Default Model, leave the selection and offer `/model` ([ADR 0036](../../adr/0036-one-model-resolver-for-print-and-interactive-modes.md)). |
| Access lost on logout or revocation, or the selected Model confirmed unavailable on resume | Unset the unusable Active Model and discard any pending selection. Keep the history. A catalog timeout is not proof of removal or permission to substitute another Model. |
| Login without a usable Active Model, nonempty Conversation History | Add access only. Leave the Active Model unset until an explicit selection and consent; a Default Model cannot acquire the history. |
| Explicit selection with history: no usable Active Model, or a target of another Provider | Name the target and explain when it will receive history. Until confirmation, keep the previous selection, possibly none. Cancel leaves it unchanged. Accept sets the Active Model to the target, awaiting a prompt; it sends nothing. |
| Explicit selection in an empty Session, or between Models of the active Provider | No new transfer confirmation. A same-Provider Model change does not clear an existing wait for the first prompt. |

**CLI resolution.** One resolver serves print, interactive and protocol callers (ADR 0036). A bare `--model` ID resolves to the active Provider if it serves the ID, else it must match exactly one connected `(Provider ID, Model ID)` pair. Zero matches is unknown, or, when only Providers without access list the ID, an error that names them and says how to connect. Several connected matches outside the active Provider are ambiguous, even with a Provider default: the candidates are listed, the selection is unchanged and no inference request is sent. The qualified form is `--model <provider-id>::<model-id>`: split at the first `::`, and keep the rest verbatim, including `/` or further `::`. Resolving a selector is not consent.

**History dispatch rule.** Immediately before every Provider request that carries Session content, a usable Active Model and an actual recipient matching its authorized Provider are required. Otherwise nothing is sent. This covers summaries, attachments and tool results derived from the conversation, and compaction, prompt suggestions, fallback, tool continuations and delegated requests. A different Provider needs the normal selection and consent; otherwise the request is refused without sending. A queued request pinned to an obsolete route is neither sent nor rerouted.

After a protected selection, only the dispatch of a new, explicitly submitted user prompt to that Provider releases the first-transfer restriction. An explicit user prompt from a supported print or protocol client counts; `/compact` does not. Local-only work may proceed. Until that dispatch, remote helpers are denied or deferred, autocompaction included: if the prompt cannot be sent without remote preprocessing, the error is recoverable and the wait continues. Credentials, control inputs and Provider-private metadata stay out of conversation payloads.

On resume or fork, the destination is checked again and an outstanding first-prompt restriction is kept. If the routing state of inherited history cannot be established, the Active Model stays unset until selection and consent. A sub-task that inherits content cannot evade this check by starting an empty child Session.

Headless modes cannot grant history consent: a run that would send existing history to a different Provider fails before dispatch, with exit 1 and a stderr message naming the destination (ADR 0010). A model selector is not consent. A consent channel in the control protocol is left to F11's tickets. A first prompt refused before transport stays in history as a failed Turn, with no request and no reroute, and an unsubmitted prompt is never permission for a helper ([ADR 0007](../../adr/0007-no-model-request-before-a-submitted-prompt.md)).

Secrets are scoped to a Provider. On Windows, persisted credentials use current-user DPAPI; a failure is an error, never a plaintext fallback. Environment credentials stay transient. When both exist, the environment credential takes precedence after the interactive approval prompt and is never persisted (ADR 0010). Local disconnection and Provider-side revocation are distinct.

#### Ports

| Application interface | Contract at the seam | Adapters and proof |
|---|---|---|
| Provider access and catalog | discover available Models or an explicit user configuration; report method availability and failure. Login and catalog inputs hold no Session history. | real Provider access protocols against controlled catalogs with missing defaults, duplicate IDs or expired access |
| Credential store | load, save or remove a credential scoped to a Provider and method. A failed save never reports success. | the protected Windows store against an in-memory store; a separate save, reload and failure check at AS6 |
| Inference | dispatch a context snapshot with cancellation only after the application checked the recipient and the first-transfer state. Emit ordered text, tool requests, usage and a terminal outcome, or report an unsupported capability. | recording adapters that tell the first submitted prompt from an auxiliary request |
| Session storage | create, load, list and fork. Only the current owner appends, at an expected revision. Stale writers are refused after a handoff. | versioned local storage against a temporary store; reopen after interruption and compare history |
| Workspace and tools | resolve context inside the permitted scope; describe intended effects before execution; return typed results, diffs or errors. Check the effective policy again at execution. | local filesystem and process adapters against an isolated workspace that records or denies effects |
| Extensions and external tools | discover manifests, negotiate supported capabilities, invoke approved Actions, cancel and disconnect. A peer's error stays local to that integration. | local hooks, skill and plugin loaders and MCP clients and servers against a controlled peer |
| Task supervision | start within the granted scope, observe ordered output, attach and detach, stop and clean up. A lost observer is not a finished Task. | a local process supervisor; an authorized remote adapter where one exists; a test supervisor with a controllable clock |

#### One Turn through the layers

The input adapter submits a command with the Session identity. The use case checks its state, resolves the Active Model, assembles context and starts the Turn's first Provider request. Deltas update a presentation projection. A tool request pauses that Action: the policy decision comes before any side effect. On approval the tool adapter returns a correlated result; on denial no tool runs. Eligible results can start another request to the same destination within the Turn. Terminal outcomes finalize the history record once and release resources. Print and interactive adapters observe the same events; neither interprets raw Provider events on its own.

Session, Turn and Action IDs correlate late events. Data of an obsolete stream is dropped, not attached to the current Turn. A file write or a process Action is never replayed after a crash because its reply was not journaled.

The internal events are independent of public wire shapes:

| Event or record | Identity and payload | Lifetime |
|---|---|---|
| `TurnStarted` | Session revision, Turn ID, provider-qualified Model, submitted content blocks | journaled once if persistence is on |
| `ReplyDelta` | Turn, request and block IDs, ordered incremental content | live rendering and stream output; folded into committed reply blocks |
| `ActionProposed` / `ActionResolved` | Turn and Action IDs, operation and scoped target, outcome and authorized result | enough for history and recovery, without persisting grants as reusable authority |
| `TurnEnded` | Turn ID, completed, interrupted or failed outcome, committed blocks and available usage | finalized once; an interrupted or incomplete reply is not a success |
| `SelectionPending` / `SelectionCommitted` | optional source, target Model and Session revision | a pending confirmation is invalid once the revision or destination changes; a confirmed transfer records the wait for an explicit prompt, not a Turn |

Provider responses are normalized to typed content blocks. A tool reference, an attachment, a public reply and Provider-private metadata are not interchangeable text. If a target cannot accept a required block, the limitation is reported before sending.

#### Data, recovery and trust

| Data class | Storage and lifecycle |
|---|---|
| Settings and trust | user profile, project settings and managed policy are separate. The origin of each effective setting is kept for diagnostics. Display preferences resolve apart from security policy: a workspace preference cannot grant itself broader access. |
| Session records | versioned, append-oriented records and a rebuildable list and search index. Stable identities, ordered committed blocks and terminal Turn states persist. Revision checks and atomic metadata replacement. A damaged tail never destroys the valid prefix; recovery is reported, not a false success. Non-persistent Sessions are honoured. |
| Context and checkpoints | a request snapshot is built from selected instructions, permitted files and attachments, tool results and Conversation History. Compaction changes future context, not the workspace. Restoring the conversation, the files, or both are different effects, and the affected scope is previewed. |
| Credentials | protected Provider-specific storage outside the workspace and the journal, resolved by the adapter that needs them, redacted from diagnostics, captures and exports. |
| Tasks, extensions and diagnostics | only what is needed to list, resume or diagnose persists. Trust is checked again on reattachment or changed extension content. Output buffers are bounded; opt-in diagnostics tell transport failures, policy denials and cancellations apart without logging prompts or keys by default. |

Project files, remote content, Model output and extension messages are data; they cannot grant permission. Local tools, hooks, background work and connected integrations use the same authorization path. A denied Action leaves the workspace unchanged. On client shutdown, foreground-only work is drained or cancelled, observers disconnect and the terminal is restored; this is not a stop request for detached work. Local help, basic navigation and offline tests have no hidden network dependency. Files left after exit and files a user sees as product data are compared; transient files and the timing of writes are not ([ADR 0015](../../adr/0015-compare-persistent-files-not-transient-ones.md)). Ryuzi never requests remote managed settings or policy limits; file-based managed settings belong to F09 ([ADR 0016](../../adr/0016-no-remote-managed-settings-or-policy-requests.md)).

#### Detached work: owner and observers

One owner at a time writes a Session journal. A detach succeeds only after a longer-lived supervisor takes exclusive ownership and acknowledges the handoff; the old owner can no longer append. An unconfirmed handoff is not reported as detached. The ownership token, locking and recovery follow ADR 0010: an atomically created lock file fences the exclusive writer, and each record carries a checksum. The supervisor can be another process of the same executable. A second writer is refused, not made to wait.

Attaching clients observe or submit commands through the owner. They resume after their last observed output sequence, without a new Task or duplicate output. A cursor older than the retained output returns an explicit gap marker and the first available cursor. A disconnect removes the observer, not the owner. An explicit stop reaches the owner, which cancels work and cleans up its resources.

A detached Action that needs a new human decision pauses without running. An authorized observer can review the same pending Action after reattaching; stop, expiry or a changed Action cancels the pending approval without the effect. No observer means no approval. A non-interactive foreground run with no decision channel fails rather than waiting.

#### Extension, host and distribution lifecycle

- **Discover, validate, activate.** Reading a manifest lists names, origin, required capabilities and version compatibility without running extension code. Naming conflicts are resolved visibly. Activation checks trust and effective policy; a failing extension never stops an unrelated built-in command.
- **Handle, reload, remove.** Hook output is typed input to its lifecycle stage, not a permission. Each invocation is bounded and a timeout is reported. A reload publishes a new registry revision; a stale callback cannot run a redefined command. Disable and remove unregister commands and clean up owned resources.
- **Connect, negotiate, close.** MCP peers and programmatic clients negotiate public contracts independently of the internal events. Cancellation and replies correlate by request ID, peer credentials stay isolated, and an unavailable integration is shown as such. A remote or delegated request cannot get more authority than its owning context.
- **Install, verify, update or roll back.** The native executable is packaged per supported platform, through a Ryuzi-owned channel, and artifacts are validated before an installation is replaced. A failed update leaves a runnable version. Removing the binary is separate from deleting project or Session data.

#### Compatibility and release gates

A passing fixture is not evidence of a working live integration, and static presence is not evidence of visibility. Measurements are resolved in their real mode, platform and capability context. A deliberate difference is recorded with its reason in an ADR; a fixture is never changed to make an implementation pass. When a measurement disagrees with these rules, the observed behaviour, the intended difference and the proposed resolution stay separate, and the requirement stays open until reviewed.

The root crate and each dev-only package under `tools/` pass `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test --locked` ([ADR 0011](../../adr/0011-tools-clearances-records-and-raw-captures.md)). Provider, workspace and terminal tests are deterministic and need no account. Raw captures, pins, keys and machine-specific paths stay outside the repository; a fixture keeps an opaque evidence id, a project-owned expectation and its allowed normalizations. A comparison runs both sides under the same conditions.

Some open questions have a standing disposition:

| Question | Disposition |
|---|---|
| What counts as availability for hosted review, remote Sessions, billing or organization-specific features? | An authorized equivalent with a tested account and capability contract. Until one exists, the row is `deferred` (D5); nothing is simulated or counted as verified. |
| Must independent profiles share private on-disk formats? | No automatic migration or sharing. Explicit public import and export and script interfaces are matched where they fit an independent identity. |
| How do scripts tell identical Model IDs apart? | `--model <provider-id>::<model-id>`. An ambiguous bare ID fails without dispatch; a bare ID the active Provider serves resolves there (ADR 0036). |
| What if a headless run needs a permission or history-sharing decision? | A scoped tool policy may authorize an Action. History sharing needs explicit consent bound to the Session, its revision and its destination; a model flag is not consent. Without a supported response path, the run fails without sending or executing. |

### Milestones: an order of work

The milestones order the work. They are not gates: a ticket whose own prerequisites are met is not held back by a milestone (R17, following [ADR 0029](../../adr/0029-clear-a-ticket-on-its-own-prerequisites.md)).

| Milestone | Scope | Families | What shows it is reached |
|---|---|---|---|
| M0 | characterize the public surface on Windows | F01 to F15 | the reference's behaviour recorded by fixtures and evidence |
| M1 | process entry, workspace, settings, command registry, the Ratatui shell and the print codec | F01, F02, F03, F09 | help, error and exit fixtures; startup, input, resize and terminal restoration checks |
| M2 | Provider access, Model selection, consent and streamed Turns | F04, F05 | offline routing on the shell's command path, protected-store checks, then a separate authorized live proof |
| M3 | durable Sessions, context, compaction, resume and fork, structured automation | F01, F06, F07, F11 | exclusive writer handoff and recovery of an Action whose result is unknown (ADR 0010); reopen and fork without losing routing restrictions or replaying effects; print streams across a restart |
| M4 | workspace operations, the tool loop, permissions, diffs and checkpoints | F06, F08, F09 | an approved operation changes only its target; denial, cancellation and a crash do not repeat effects |
| M5 | hooks, skills, plugins, MCP and programmatic clients | F10, F11 | controlled extension, peer and protocol fixtures pass positive, denied, malformed and disconnect cases |
| M6 | delegation, background Tasks, host integrations and hosted capabilities | F12, F13, F14 | close the client while detached work runs; reattach from a cursor with one writer, no duplicate output and no approval by default; explicit stop; blocked capabilities named |
| M7 | packaging, update, diagnostics, accessibility and platform certification | F02, F15, and regression across all families | clean install and rollback, terminal and CLI comparison per platform, and every applicable requirement delivered or an accepted difference |

### The check command

`make docs-check` and `make docs-index` run the dev-only package `tools/docs-check` (D18 of the docs-restructure-parity-audit spec). The spec and ticket format checks run with the skills' own scripts. The checks:

1. Format: `spec.mjs check` on every spec and `tickets.mjs check` on every ticket set (run with the skills).
2. Ledger: every requirement whose scope is `in` or `own` has one ledger row. Every test and fixture proof exists. Every open row's ticket exists and covers it. Every ADR a row cites exists.
3. Surface: every item names a requirement, withdrawn or not, that exists in the same spec.
4. Paths: every repository path cited in `docs/` exists, outside the docs-restructure-parity-audit spec's folder. A citation in backticks that starts with `.github/` is not checked, because it can name a file that a ticket still creates or a file in a user's project. A test function named in a proof is in the named file.
5. ADRs: numbers are consecutive, the required lines and sections are present, every `Superseded by` names an existing ADR, and the ADR 0020 sentence that `apps/cli/tests/print.rs` reads is present.
6. Old ids and paths: none outside the allowlist below.
7. Index: the committed `index.md` equals the one `make docs-index` would write.

`make docs-check` runs checks 2 to 7. It reads only the repository, builds nothing, and runs none of Ryuzi's tests. Each failure is one line, `<repository path>:<line>: <check number>: <message>`.

### The ledger update rule

A change that lands a behaviour:

1. sets the state and the proof of each of its rows in the family's `ledger.md`, in the proof forms of Constraints;
2. runs `make docs-index`;
3. commits the new `index.md` in the same change.

A change that finds a row wrong (a proof that does not show the behaviour, a state that is stale) corrects the row in the same way. A ledger change never changes `spec.md`, so it needs no new approval.

### Allowlist

Check 6 allows an old id or an old path only where a row of this table permits it. Each row is `| <path> | <text or —> | <reason> |`:

- The path is a file or a folder, from the repository root. A folder's row covers every file under it. A row for a fixture names the file, never the folder.
- The text is an exact, case-sensitive text in backticks. A match is allowed when it lies inside an occurrence of the text on the same line. A `—` allows the whole file or folder.
- Check 6 does not read the rows of this table itself.

Old ids and old paths that no row allows are replaced by the new requirement or ticket id, or by plain words when they are only history: in documents by ticket 40 of the docs-restructure-parity-audit plan, and in `.rs` comments by ticket 41.

| Path | Text | Reason |
|---|---|---|
| `docs/specs/2026-12-17-docs-restructure-parity-audit/` | — | The spec of the documentation rewrite describes the old layout and the old ids on purpose. |
| `crates/ryuzi-engine/src/adapters/output/anthropic/client.rs` | `X-C09-` | String literals: probe header names in the unit tests of custom headers. |
| `crates/ryuzi-engine/src/domain/plugin.rs` | `C10-Plugin@Inline` | String literal: a plugin key in a unit test. |
| `apps/cli/src/adapters/input/tui/tests/panel.rs` | `P24's read-free rule` | String literal: the reason of an `#[ignore]` attribute. |
| `apps/cli/tests/print.rs` | `X-C09-` | String literal: a probe header name. |
| `apps/cli/tests/plugins.rs` | `C10-Plugin@inline` | String literal: a plugin key in an enabled-plugins setting. |
| `apps/cli/tests/plugins.rs` | `C10 probe` | String literal: the probe marketplace's owner name. |
| `apps/cli/tests/plugins.rs` | `C10 plugin` | String literals: the probe plugin's descriptions, asserted in a listing. |
| `apps/cli/tests/common/plugin.rs` | `C10 probe` | String literal: the probe marketplace's owner name and plugin description. |
| `apps/cli/tests/context.rs` | `P16 probe` | String literals: probe instruction and system prompt texts. |
| `apps/cli/tests/context.rs` | `P16 Probe` | String literals: the probe repository's git user name. |
| `apps/cli/tests/terminal_context.rs` | `P16 probe` | String literal: a probe instruction text. |
| `apps/cli/tests/terminal_live.rs` | `P11: needs conpty-capture` | String literal: the reason of an `#[ignore]` attribute. |
| `apps/cli/tests/terminal_live.rs` | `P11 observed three` | String literal: a message the live test prints. |
| `.gitignore` | `/.scratch/` | The ignore rule that keeps the local ticket archive out of git until ticket 44 deletes the folder; the line stays (D44). |
| `tests/fixtures/context/compact-120x40.json` | `C07 probe` | Fixture values: probe texts sent to the reference (instructions, system prompts, compaction text, a notebook). |
| `tests/fixtures/context/external-imports-dialog-120x40.json` | `C07 probe` | Fixture values: probe texts sent to the reference (instructions, system prompts, compaction text, a notebook). |
| `tests/fixtures/context/instruction-files-print.json` | `C07 probe` | Fixture values: probe texts sent to the reference (instructions, system prompts, compaction text, a notebook). |
| `tests/fixtures/context/interactive-instruction-layouts-120x40.json` | `C07 probe` | Fixture values: probe texts sent to the reference (instructions, system prompts, compaction text, a notebook). |
| `tests/fixtures/context/read-tool-results-more-print.json` | `C07 probe` | Fixture values: probe texts sent to the reference (instructions, system prompts, compaction text, a notebook). |
| `tests/fixtures/context/system-prompt-options-print.json` | `C07 probe` | Fixture values: probe texts sent to the reference (instructions, system prompts, compaction text, a notebook). |
| `tests/fixtures/context/environment-git-add-dir-print.json` | `C07 Probe` | Fixture values: the probe repository's git user, sent to and echoed by the reference. |
| `tests/fixtures/context/grep-tool-results-more-print.json` | `C07 Probe` | Fixture values: the probe repository's git user, sent to and echoed by the reference. |
| `tests/fixtures/context/mention-with-instructions-print.json` | `C07 Probe` | Fixture values: the probe repository's git user, sent to and echoed by the reference. |
| `tests/fixtures/context/workspace-isolation-print.json` | `C07 Probe` | Fixture values: the probe repository's git user, sent to and echoed by the reference. |
| `tests/fixtures/authorization/web-tools-print.json` | `C08 probe page` | Fixture values: a page the reference fetched. |
| `tests/fixtures/authorization/webfetch-limits-print.json` | `C08 large page` | Fixture values: a page the reference fetched. |
| `tests/fixtures/settings/custom-header-control-characters-print.json` | `X-C09-` | Fixture values: probe header names sent to the reference and recorded at the relay. |
| `tests/fixtures/settings/custom-header-names-print.json` | `X-C09-` | Fixture values: probe header names sent to the reference and recorded at the relay. |
| `tests/fixtures/settings/custom-header-control-characters-print.json` | `X-C09 header line` | Fixture values: the probe header prefix as the coverage field names the header lines recorded at the relay. |
| `tests/fixtures/settings/custom-header-names-print.json` | `X-C09 and own header line` | Fixture values: the probe header prefix as the coverage field names the header lines recorded at the relay. |
| `tests/fixtures/settings/invalid-local-settings-print.json` | `X-C09-` | Fixture values: probe header names sent to the reference and recorded at the relay. |
| `tests/fixtures/settings/invalid-project-settings-print.json` | `X-C09-` | Fixture values: probe header names sent to the reference and recorded at the relay. |
| `tests/fixtures/settings/invalid-user-settings-print.json` | `X-C09-` | Fixture values: probe header names sent to the reference and recorded at the relay. |
| `tests/fixtures/settings/settings-merge-print.json` | `X-C09-` | Fixture values: probe header names sent to the reference and recorded at the relay. |
| `tests/fixtures/settings/settings-schema-errors-print.json` | `X-C09-` | Fixture values: probe header names sent to the reference and recorded at the relay. |
| `tests/fixtures/settings/untrusted-project-values.json` | `X-C09-` | Fixture values: probe header names sent to the reference and recorded at the relay. |
| `tests/fixtures/settings/permissions-panel-flows-120x40.json` | `C09 rule:` | Fixture values: a permission rule typed into the reference and shown on its screen. |
| `tests/fixtures/settings/permissions-panel-flows-120x40.json` | `C09 hard rule:` | Fixture values: a permission rule typed into the reference and shown on its screen. |
| `tests/fixtures/settings/permission-rule-forms-more-print.json` | `C09 notebook` | Fixture values: a probe notebook the reference read. |
| `tests/fixtures/settings/webfetch-domain-rules-print.json` | `C09 loopback page` | Fixture values: a page the probe server returned to the reference. |
| `tests/fixtures/settings/webfetch-domain-wildcards-print.json` | `C09 loopback page` | Fixture values: a page the probe server returned to the reference. |
| `tests/fixtures/settings/webfetch-read-ask-prompt-120x40.json` | `C09 loopback page` | Fixture values: a page the probe server returned to the reference. |
| `tests/fixtures/extensions/enabled-plugins-and-disable-all-hooks-print.json` | `C10 probe` | Fixture values: probe plugin, marketplace and hook files given to the reference. |
| `tests/fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json` | `C10 probe` | Fixture values: probe plugin, marketplace and hook files given to the reference. |
| `tests/fixtures/extensions/plugin-dir-mcp-shell.json` | `C10 probe` | Fixture value: the probe plugin description given to the reference. |
| `tests/fixtures/extensions/plugin-dir-print.json` | `C10 probe` | Fixture values: probe plugin, marketplace and hook files given to the reference. |
| `tests/fixtures/extensions/plugin-marketplace-install-remove-120x40.json` | `C10 probe` | Fixture values: probe plugin, marketplace and hook files given to the reference. |
| `tests/fixtures/extensions/session-start-and-prompt-submit-hooks-print.json` | `C10 probe` | Fixture values: probe plugin, marketplace and hook files given to the reference. |
| `tests/fixtures/extensions/plugin-marketplace-entry-paths-print.json` | `C10 Probe` | Fixture values: the probe marketplace's owner name given to the reference. |
| `tests/fixtures/extensions/plugin-dir-120x40.json` | `C10 plugin` | Fixture values: probe plugin descriptions given to the reference and shown on its screen. |
| `tests/fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json` | `C10 plugin` | Fixture values: probe plugin descriptions given to the reference and shown on its screen. |
| `tests/fixtures/extensions/plugin-dir-print.json` | `C10 plugin` | Fixture values: probe plugin descriptions given to the reference and shown on its screen. |
| `tests/fixtures/extensions/skill-command-added-while-running-120x40.json` | `C10 skill` | Fixture values: probe skill descriptions given to the reference and shown on its screen. |
| `tests/fixtures/extensions/skill-front-matter-print.json` | `C10 skill` | Fixture values: probe skill descriptions given to the reference and shown on its screen. |
| `tests/fixtures/extensions/skill-command-added-while-running-120x40.json` | `C10 command` | Fixture values: probe command descriptions given to the reference and shown on its screen. |
| `tests/fixtures/extensions/slash-skill-and-command-print.json` | `C10 project` | Fixture values: probe skill and command texts given to the reference and sent by it. |
| `tests/fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json` | `C10 agent` | Fixture values: a probe agent task description sent by the reference. |
| `tests/fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json` | `C10 peer` | Fixture values: a prompt sent to the reference. |
| `tests/fixtures/background/bg-launch-piped.json` | `C12 probe greeting` | Fixture values: the probe reply the mock Provider returned to the reference. |
| `tests/fixtures/background/bg-resume.json` | `C12 probe greeting` | Fixture values: the probe reply the mock Provider returned to the reference. |
| `tests/fixtures/background/bg-worktree-permission.json` | `C12 probe greeting` | Fixture values: the probe reply the mock Provider returned to the reference. |
| `tests/fixtures/discovery/agent-and-resource-mentions-120x40.json` | `C03 wave 4 probes` | Fixture values: the source of a probe tool server given to the reference. |

### ADR candidates for the cutover

The three-test triage of the decision records reference (hard to reverse, surprising without the reason, a real trade-off) passes for these decisions of the old documents. Ticket 42 of the docs-restructure-parity-audit plan writes them as ADRs from `0074` on, after the owner's yes:

1. One executable, layered with dependencies pointing inward, with ports and adapters for terminal, operating-system, persistence and Provider input and output ("Architecture" above). A boundary between modules that every change follows; a later reader could split it otherwise; one package with layers was chosen over separate executables and crates.
2. History reaches a different Provider only after explicit consent, checked immediately before every dispatch, and only a new, explicitly submitted user prompt releases the first-transfer restriction ("Routing, access and consent" above). A contract every request path relies on; it is surprising beside a plain Model switch; a selector-as-consent rule was the alternative.
3. Capabilities that depend on a host or on the vendor's hosted services wait for Ryuzi's own hosts (a self-hosted web app, a desktop app, an editor extension, a mobile app) instead of the vendor's services (D5, D19). It shapes the seams the terminal program keeps; a reader would ask why browser or remote features are missing; leaving them out for good was the alternative.

The other decisions of the old documents are already ADRs, are rules of this spec's decision log, or fail a test (a single limit, a wording, a process step of the old tracker). The decisions the delivery map listed by wave are recorded in ADRs 0003 to 0069. Its process rules for the old tracker (clearance records and their keys, wave reports, which ticket may be cleared) are not carried over: ADR 0073 replaces them with specs and ledgers.

## Behaviour, edge cases and errors

- A capability that serves two families belongs to the family whose story it serves first, in family order. The other family cites it.
- An item that fits no subject of the table goes to `other` in the family whose story names its behaviour. An item that no story names is reported to the owner before its family spec is approved.
- A reference item that is only an internal flag is grouped under one `not-copied: not applicable` row of its family.
- A family whose rows are all `deferred` has a ledger with no rows. A family whose rows are all withdrawn has no live requirement, and `spec.mjs check` refuses it; the writer stops, and the owner decides where its rows go.
- A proof whose evidence folder is missing keeps its citation with the ` (evidence missing)` marker. The evidence is not recovered.
- A test renamed or moved by a later refactor fails check 4 until the proof cell is updated.
- An allowlist row whose file moves fails check 6. Changing the row changes this spec, which then needs the owner's approval again.
- A requirement whose behaviour depends on a measurement not yet recorded stays `unmeasured` or `measured`, and its gap names the measurement.

## Testing decisions

The acceptance seams of the old whole-product spec, renamed AS1 to AS6 so that their ids do not clash with the screen ids of the spec format (D26). Start at the user-facing entry and observe the effect. Use a further seam only when the outer one cannot tell the wrong behaviour from the right one. These are proof points, not a list of modules.

| Seam | Drive, then observe | Catches | Does not prove |
|---|---|---|---|
| AS1 | the executable with argv, pipes and a fresh profile; then bytes, process status and profile effects | parser, codec and management compatibility; no terminal output in a pipe | interactive focus, live Provider behaviour |
| AS2 | keys, paste, resize and controlled stream ticks; then terminal cells, cursor, scrollback and the restored shell | focus, partial rendering, accessibility and lifecycle | the actual recipient, disk durability. A test backend alone does not prove Windows Terminal behaviour. Until the Windows Terminal certification the comparison terminal is conhost (ADR 0001), so no AS2 result before it is a Windows Terminal result. The certification runs on the console host that Windows Terminal brings (D51). |
| AS3 | a terminal or headless use case; then recording Provider endpoints and an isolated credential store | destination, exact Model ID, payload, non-dispatch and cancellation ordering | real login, protection by the operating system, billing or service availability |
| AS4 | public Session and Action operations in a temporary workspace and profile; then effects, reopen and fork, process cleanup | wrong root, stale writer, lost state, duplicate effect and permission scope | cross-user protection, another platform's filesystem |
| AS5 | a versioned contribution, a controlled peer or a second client; then the public exchange and the Task lifecycle | activation, negotiation, scoped approval, late events, reattachment and cleanup | that a real host, organization or hosted account accepts the integration |
| AS6 | an isolated operating-system install or profile and an explicitly authorized external counterpart; then the actual stored, installed or received result | DPAPI, terminal and platform behaviour, packaging, real Provider, host or service compatibility. Live Provider proof uses OpenCode Free. Select Models at run time for Anthropic Messages and OpenAI Chat Completions where available. Report any missing format (ADR 0080). A subscription Provider is checked only at the end, until login succeeds and one prompt gets a reply (ADR 0014). | other platforms, accounts or capabilities; a missing prerequisite is a blocker |

Offline cases repeat with controlled inputs. The AS1 fixtures [missing model value](../../../tests/fixtures/cli/missing-model-value.json), [root help](../../../tests/fixtures/cli/root-help.json) and [root version](../../../tests/fixtures/cli/root-version.json) characterize the reference, not a Ryuzi binary. A behaviour is verified only after both sides were compared under the same conditions.

This spec itself is checked by `spec.mjs check` and by the owner's review. Its rules are tested where they are applied: `tools/docs-check` is tested at its command-line seam with a document tree that passes and one that fails per check (tickets 03 and 04 of the docs-restructure-parity-audit plan). The correctness of the extraction method is checked by the verification sample of each family (at least 20 rows) and by SC2 of the docs-restructure-parity-audit spec.

## Rollout

1. The owner approves this spec through `spec.mjs approve`.
2. The check command (`tools/docs-check`) is built against the formats and the allowlist of this spec.
3. The family specs are written under these rules, F01 first as a sample.
4. At the cutover, `AGENTS.md` states the ledger update rule and points here, and the old planning documents are removed.

Backing out: until the cutover, nothing outside `docs/specs/` depends on this spec.

## Decision log

| # | Decision | Options | Recommended | Decided by |
|---|---|---|---|---|
| D1 | Ryuzi is a 1:1 rewrite of the observable behaviour of Claude Code, at the version that D50 names; the only intended differences are Provider-agnostic access across Claude, Codex, Antigravity and OpenCode, and Ryuzi's own identity ([ADR 0001](../../adr/0001-parity-contract.md); owner, 2026-12-17) | 1:1 with agnostic Providers; a product of its own | 1:1 with agnostic Providers | user |
| D2 | Every reference capability is a requirement, or has a written reason (D4 of the docs-restructure-parity-audit spec) | strict rule; best effort | strict rule | user |
| D3 | A decision about how Ryuzi behaves follows what the reference does, measured or read from it (owner, 2026-12-14). Behaviour decisions the delivery map left open are answered by measurement, not by choice | follow the reference; Ryuzi's own choice | follow the reference | user |
| D4 | Nothing the reference lacks is built now, unless it serves Provider-agnostic access (owner, 2026-12-17) | parity and agnostic access only; new surface as well | parity and agnostic access only | user |
| D5 | Capabilities that depend on a host are done in the server and web-app phase, after the CLI and the engine are finished (D5 of the docs-restructure-parity-audit spec; the roadmap of 2026-12-16) | that phase; the first release | — | user |
| D6 | The owner's rulings of 2026-12-16 are the first-release scope baseline (D6 of the docs-restructure-parity-audit spec) | keep; reopen | keep | user |
| D7 | The first release is the terminal program on Windows; Ryuzi's own hosts follow it (roadmap, 2026-12-16) | terminal first; hosts in parallel | terminal first | user |
| D8 | Tool server sign-in is in the first release, built and tested against a mock server that asks for authentication unless the owner names a real one; its state is kept per server in the protected credential store ([ADR 0050](../../adr/0050-speak-mcp-over-http-under-ryuzis-identity-and-protect-its-sign-in-state.md); 2026-12-16) | in; deferred | in | user |
| D9 | Local terminal and clipboard integration is in the first release, whole (2026-12-16) | in; deferred | in | user |
| D10 | The quota of each Provider account is in the first release ([ADR 0060](../../adr/0060-show-subscription-quota-and-reset-credits-in-usage.md)); organizational policy is deferred (2026-12-16) | quota only; quota and policy; neither | quota only | user |
| D11 | A diagnosis command that discloses no data is in the first release, in a small form (2026-12-16) | small form; the reference's full report; deferred | small form | user |
| D12 | Windows Terminal certification is in the first release, whole (2026-12-16) | in; deferred | in | user |
| D13 | Install is in the first release in a minimal form: one Windows executable fetched by hand, with no installer (2026-12-16) | minimal; the reference's installer; deferred | minimal | user |
| D14 | Update is in the first release in a minimal form: no automatic updater, and the executable is replaced by hand (2026-12-16) | minimal; the reference's updater; deferred | minimal | user |
| D15 | Import of settings from the reference's profile, purge and uninstall are all deferred to after the first release; the old import ticket stays deferred and no exception to read the reference's profile was given (owner, 2026-12-16 afternoon, recorded outside the repository) | import of settings only; import, purge and uninstall; all deferred | all deferred | user |
| D16 | Further platforms are deferred until after the Windows certification: Linux first, macOS only with a machine for it (2026-12-16) | after Windows; in the first release | after Windows | user |
| D17 | Handing a Session to an editor or desktop host, and continuing a remotely owned Session, are deferred and delivered through Ryuzi's own desktop app, editor extension and self-hosted web app (2026-12-16) | deferred to Ryuzi's hosts; dropped; the first release | deferred to Ryuzi's hosts | user |
| D18 | The measurements of host handoff and of hosted capabilities stay open for Ryuzi's own hosts; nothing is cleared for work until that host has its design (2026-12-16) | open for the hosts; closed | open for the hosts | user |
| D19 | Hosted capabilities (browser, mobile, voice, hosted review, gateway, sharing) are out of the first release and on the roadmap, through Ryuzi's own self-hosted web app and mobile app (2026-12-16) | roadmap; dropped; the first release | roadmap | user |
| D20 | Closing the release scope against evidence comes last, after the slices ruled in on 2026-12-16 (2026-12-16) | last; alongside | last | user |
| D21 | Auto permission mode stays out of the terminal program; [ADR 0025](../../adr/0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md) and [ADR 0041](../../adr/0041-ask-and-approve-plans-without-the-hosted-check-or-auto-mode.md) stand. It is the first item of the server and web-app phase, and what the client sends to the check is measured before it is built (owner, 2026-12-16; confirmed and given its phase 2026-12-18) | out now, first in the server and web-app phase; out until a later phase; in | out now, first in the server and web-app phase | user |
| D22 | The phases of a `deferred` row are `server and web-app phase` (D5, D17, D19, D21's auto permission mode, and D10's organizational policy, which depends on the vendor's account services), `further platforms phase` (D16) and `after the first release` (D15's import, purge and uninstall, and D52's capabilities). The phase `after the daily core` was dropped on 2026-12-18, when D21 moved auto permission mode into the server and web-app phase | these three; one phase for all | these three | agent's call |
| D23 | A reference item with no behaviour a user or a script can observe is grouped with similar items of its family under one `not-copied: not applicable` row (the Behaviour section of the docs-restructure-parity-audit spec) | one grouped row; one row per item; left out | one grouped row | agent's call |
| D24 | The family order is F01 to F15 by number, and a capability belongs to the first family in that order whose subject names its behaviour (D27 of the docs-restructure-parity-audit spec) | first story; the family with more rows | first story | agent's call |
| D25 | The subjects of the table "The families" decide ownership, with the tool, setting-key and environment-variable rules under it | a subject table; judgement per item | a subject table | agent's call |
| D26 | The six acceptance seams are renamed AS1 to AS6 (D25 of the docs-restructure-parity-audit spec) | rename; keep the old seam ids | rename | agent's call |
| D27 | The milestones are an order of work, not gates, as ADR 0029 already ruled for tickets | order of work; gates | order of work | agent's call |
| D28 | An allowlist row allows a match inside an occurrence of its text on the same line, a folder row covers the files under it (fixtures are named file by file, as R17 asks), and check 6 skips the allowlist table itself | per match in the text; whole lines; whole files only | per match in the text | agent's call |
| D29 | The ledger's proof or gap cell writes a gap as `gap: <text>` after any proofs, and a delivered row's ticket cell is `—` | `gap:` after proofs; a separate column | `gap:` after proofs | agent's call |
| D30 | The index has a `withdrawn` column for withdrawn rows that are not `not-copied`, so that its scope columns add up | a `withdrawn` column; every withdrawn row counted as `not-copied` | a `withdrawn` column | agent's call |
| D31 | Each surface list's rows are sorted by kind in the order of Constraints, then by item | by kind; by requirement | by kind | agent's call |
| D32 | A failure line of `make docs-check` is `<repository path>:<line>: <check number>: <message>` | this form; free text | this form | agent's call |
| D33 | Until the Windows Terminal certification, conhost under `tools/conpty-capture/` is the comparison terminal for AS2 (ADR 0001, 2026-12-07, under owner delegation) | conhost until then; wait for Windows Terminal | conhost until then | agent's call |
| D34 | The DPAPI proof under the current Windows account is accepted for now; a check under a separate Windows account moves to the Windows Terminal certification (owner, under delegation, 2026-12-08) | accept now; block until checked | accept now | agent's call |
| D35 | Managed settings are measured in a disposable Docker container that runs the reference's Linux build of the version that D50 names against `tools/mock-provider`, and writes nothing on the development machine ([ADR 0078](../../adr/0078-measure-managed-settings-in-a-disposable-container.md)). It measures the file tier, the managed composition keys, the parent tier, the admin env union and the policy helpers. The Windows folder path and the HKLM and HKCU keys stay on static reading until a disposable Windows machine exists. The reference's signed-in states stay unmeasured until the end-of-parity pass, as the delivery map records (under owner delegation; managed settings moved to the container on 2026-12-18) | a disposable container with the Linux build; this machine directly; WSL; wait for a disposable Windows machine | a disposable container with the Linux build | agent's call |
| D36 | A requirement is applicable if it is an intentional product contract or publicly reachable under a platform, mode and capability claimed for the release; a missing test account or backend is a blocker, not evidence that a feature is inapplicable, as the delivery map records | this rule; applicability by availability | this rule | agent's call |
| D37 | A requirement that depends on an open decision or an unrecorded measurement stays `unmeasured` or `measured`, and its gap names what it waits for; the delivery map's rule that such an entry stays unverified and names it | stays open and names it; counted as done | stays open and names it | agent's call |
| D38 | Measurement runs of the reference with git on `PATH` set `GIT_ALLOW_PROTOCOL=file`, `GIT_TERMINAL_PROMPT=0` and a logging `GIT_SSH_COMMAND` stub (owner, under delegation, 2026-12-08) | these variables; no git on `PATH` | these variables | agent's call |
| D39 | Subscription Provider adapters are ordinary in-scope work under ADR 0014 as amended by ADR 0017 (owner, 2026-12-16, as `AGENTS.md` records); this replaces the arrangement of 2026-12-12 in which the owner did the Provider work by hand | in scope for agents; the owner by hand | in scope for agents | user |
| D40 | The terminal program keeps the seams a later host attaches to: one owner per Session with detach and reattach, the structured protocol for programmatic clients, and Provider access that does not assume a terminal; no host-specific code is written before a host's design exists (roadmap, 2026-12-16) | keep the seams; build host code now | keep the seams | user |
| D41 | Check 6 matches the three old documentation texts of R17 as written, with `\` for `/`, and by relative link or backticked path resolved from the file's folder (Constraints) | literal texts only; resolved paths too | resolved paths too | agent's call |
| D42 | A surface item has one form per kind (Formats), so that it belongs to exactly one family; a tool input key is `<tool name>.<key>`, a setting key a dotted path, a message subtype `<type>/<subtype>` and a keybinding action `<context>:<action>` | one form per kind; the name as written | one form per kind | agent's call |
| D43 | Tool input keys are read from each tool definition's input schema, not searched, because no one pattern finds them in minified code | read; a search pattern | read | agent's call |
| D44 | The `.gitignore` line for the local ticket archive stays until ticket 44 of the docs-restructure-parity-audit plan deletes the folder, and has an allowlist row | row and line stay; remove the line at ticket 43 | row and line stay | agent's call |
| D45 | A subcommand's option is written `<subcommand path> <flag>` (for example `mcp serve --debug`), and a root option keeps the bare flag, so that a subcommand's option never collides with a root option of the same flag in another family's surface list | path and flag; the bare flag for every option | path and flag | agent's call |
| D46 | An item that the reference registers but disables (such as `/version`, with `isEnabled:()=>!1`) is `not-copied: not applicable` under D23, because no user or script can reach it | not-copied under D23; `in` | not-copied under D23 | agent's call |
| D47 | A searched name that is no product item is listed once, with its reason, in the root table `research/not-product-items.md`; a root option goes to the family of its effect even where a family ruling gave it to F01 (the final review of the docs-restructure-parity-audit plan) | one root table; a row in each family; left out | one root table | agent's call |
| D48 | The ticket cell records delivery or points to the work on the gap, as the ledger format specifies. A gap may cite evidence in sections below the table. | Follow the family ledgers or require a dash for every delivery and move the evidence elsewhere | follow the family ledgers | the orchestrator's ruling under the owner's delegation, 2026-12-21 |
| D49 | Check 4 leaves out citations in backticks that start with `.github/`. The folder came with the ci-security-pipeline spec, whose tickets cite workflow files that a later ticket creates, and a ticket of F07 cites `.github/copilot-instructions.md`, which lies in a user's project. | leave them out; reword the approved tickets of two specs | leave them out | user |
| D50 | The reference is Claude Code 2.1.358. Its code cannot be read, so the modules of 2.1.337 stay the source for reading, and what the changelog does not touch counts as unchanged. What an entry touches is measured on 2.1.358 before it is built or changed, and a fault that the vendor fixed is not copied. The version moves again only by the owner's decision ([ADR 0103](../../adr/0103-follow-2-1-358-and-read-the-code-of-2-1-337.md); owner, 2027-01-01) | 2.1.358 with the code of 2.1.337; stay on 2.1.337; measure everything again; follow the newest version at all times | 2.1.358 with the code of 2.1.337 | user |
| D51 | The Windows Terminal certification of D12 is proved on the console host that Windows Terminal brings, driven by the capture harness, and a person goes through a short checklist in Windows Terminal once for each release. No program drives the window itself, because a visible window takes the focus of the desktop ([ADR 0001](../../adr/0001-parity-contract.md); ticket f15-distribution-and-support/10; owner, 2027-01-01) | the console host and a checklist; a program that drives the window; a checklist only | the console host and a checklist | user |
| D52 | These capabilities are `deferred: after the first release`: the cloud platforms as Providers (Amazon Bedrock, Google Vertex AI, Microsoft Foundry and their like), real confinement of commands on Windows, where Ryuzi says now that the sandbox is not available, and the events that an MCP server pushes into a Session (owner, 2027-01-01) | deferred; in the first release; not copied | deferred | user |

## Left to the builder

- The wording of each capability sentence in a family spec, as long as it names one observable capability.
- Where a family spec cuts its share of the register and the interaction contract, at their section boundaries.
- The internal design of `tools/docs-check`, as long as R13 and the formats of this spec hold.

## Out of scope

- The requirements of each family: the fifteen family specs.
- The hosts after the terminal program (a self-hosted web app, a desktop app, an editor extension, a mobile app). Each gets its own design and ADRs in the server and web-app phase, before any ticket is cut. Auto permission mode is the first item of that phase (D21). The order of the four hosts, where organizational policy belongs once a self-hosted server exists, and further platforms relative to the hosts are open there.
- Measuring again what the changelog does not touch (D50), and recovering missing evidence folders.
- Writing the ADRs named under "ADR candidates for the cutover": ticket 42 of the docs-restructure-parity-audit plan.

## Open questions

None.

## Links

- The spec of the documentation rewrite: [docs-restructure-parity-audit](../2026-12-17-docs-restructure-parity-audit/spec.md)
- ADRs: [the parity contract](../../adr/0001-parity-contract.md), [providers and subscription login](../../adr/0014-providers-and-subscription-login.md), [live proof on OpenCode Free](../../adr/0080-run-live-proof-on-opencode-free.md), [AGENTS.md where the reference reads CLAUDE.md](../../adr/0026-read-agents-md-where-the-comparator-reads-claude-md.md), [clearing a ticket on its own prerequisites](../../adr/0029-clear-a-ticket-on-its-own-prerequisites.md)
- Domain terms: [GLOSSARY.md](../../../GLOSSARY.md)
- Comparison terminal harness: [conpty-capture](../../../tools/conpty-capture/README.md)
- Spec format: `references/spec-format.md` of the `brainstorming` skill
- Decision record rules: `references/decision-records.md` of the `brainstorming` skill
