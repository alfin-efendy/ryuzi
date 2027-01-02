---
title: "F13 Host handoff: the clipboard, deep links into a local terminal, editor hosts and the desktop host"
spec_id: f13-host-handoff
status: approved
size: standard
created: 2026-12-18
approved: "2027-01-02 by alfin-efendy"
approved_digest: "sha256:c7882bc075a7a6bef3067f34b8012422b72e71f1d0e47e4c91b9049b2a074906"
language: id
published: []
tickets: ""
tracker: ""
tracker_epic: ""
---

# F13 Host handoff: the clipboard, deep links into a local terminal, editor hosts and the desktop host

## Summary

This family spec lists every capability of Claude Code 2.1.337 (the reference) that the root spec `product-parity` places in F13: copying to the clipboard, deep links that open a Session in a local terminal, the editor (IDE) integration, and handing a Session to the vendor's desktop app or running inside it. Each capability is one requirement row with its reference evidence and its scope. The state of each row and its proof live in [ledger.md](ledger.md), and every reference item of the family is listed with its owning row in [research/surface.md](research/surface.md). Agents are the main readers.

## Intent and success

The family's story, from the root spec: "As a user with an optional host integration, I can choose the destination and tell whether the handoff happened." Its distinguishing observation: "Check a missing dependency, cancelled handoff and an authorized host receiving exactly the intended data. No silent clipboard, file or account transfer."

The owner's words on the rewrite (2026-12-17): "tetap fokus kita rewrite claude code 1:1 dengan perbedaan hanya di provider yang agnostic".

- **SC1** An agent picks any row of `research/surface.md`, finds its requirement in this file, and, for a requirement whose scope is `in`, finds its state, proof or gap in `ledger.md`.
- **SC2** `spec.mjs check` passes on this file, and `make docs-check` reports no failure for this folder other than the open ticket cells of `ledger.md` (until the family's tickets exist).

## Goals, non-goals, anti-goals

- Goal: every F13 item the extraction method of the root spec returns is owned by one row here.
- Goal: the local half of the family (the clipboard and deep links into a local terminal) is separated from the host half (editors and the desktop app), so that the first release builds the first and keeps the seams of the second (product-parity/D9, product-parity/D17, product-parity/D40).
- Non-goal: closing a gap or measuring the reference again. Every `in` row stays `unmeasured` until it is measured.
- Non-goal: designing Ryuzi's own editor extension or desktop app. Each gets its design in the server and web-app phase (product-parity, Out of scope).
- Anti-goal: a copy or a handoff that happens without the user's action, or that reports success when nothing reached the destination.

## Requirements

| Id | Capability | Reference evidence | Scope |
|---|---|---|---|
| **R1** | `/copy` copies the latest assistant reply to the clipboard, and `/copy N` the Nth latest; with no reply, an N that is not a positive integer, or an N past the last reply, it shows the recorded message and copies nothing. | chunk-apeq4vjx.js: "name:"copy",description:"Copy the last response to clipboard (/copy 2 for the one before)""; chunk-sh96k28f.js: "return o("No assistant message to copy"),null" | in |
| **R2** | When the reply holds code blocks or quotes, `/copy` opens a picker of the full response and each block, where `w` writes the chosen part to a file, with an "Always copy full response" choice that sets `copyFullResponse`; with `copyFullResponse` on, it copies the full response without the picker. | chunk-sh96k28f.js: "if(he==="always"){if(!_e().copyFullResponse)await Ye(ot,u)"; chunk-sh96k28f.js: "label:"Always copy full response"" | in |
| **R3** | A copy writes the text to the native clipboard, loads it into the tmux buffer inside tmux and writes an OSC 52 sequence to the terminal (wrapped for tmux or screen) as the reference does, and its notice names the path the reference reports for the platform (native clipboard, tmux buffer, OSC 52 or none). `/copy` also writes a temporary `response.md` or `copy.md` and names it; the export dialog writes no file. | chunk-fkfff33e.js: "osc52:"sent to your terminal's clipboard",none:"not copied to clipboard"}"; chunk-sh96k28f.js: "var J="response.md",te="copy.md"" | in |
| **R4** | On Linux the native clipboard tool is chosen from `WAYLAND_DISPLAY` and `DISPLAY` (wl-copy, then xclip or xsel); it waits for the Linux certification (product-parity/D16). | chunk-g2fmx5fx.js: "let{display:e,waylandDisplay:n}=U();if(n&&await op("wl-copy"))" | deferred: further platforms phase |
| **R5** | At the start of an interactive Session the reference registers its deep link protocol handler with the operating system unless it is already registered; after a registration that failed for lack of permission or space it writes a marker file and retries only after a wait; it registers nothing when `disableDeepLinkRegistration` is `disable`. | chunk-e0vrc82c.js: "Auto-registered claude-cli:// deep link protocol handler"; chunk-w5hzhzjk.js: "describe("Prevent claude-cli:// protocol handler registration with the OS")" | in |
| **R6** | `--handle-uri <uri>` parses a deep link and opens a terminal program in the link's folder (on Windows: Windows Terminal, else PowerShell 7, else Windows PowerShell, else the Command Prompt) running a Session with the link's prompt filled in but not sent; a link it cannot parse, a link that puts a git address into `/plugin install`, or a terminal program that fails to start gives the recorded error on stderr and status 1. | chunk-sk23fbq3.js: "let v=B_e((b)=>b==="--handle-uri")"; chunk-x2q84p4s.js: "Couldn't open a terminal. Make sure a supported terminal app is installed." | in |
| **R7** | A Session launched from a deep link takes the hidden launch options `--deep-link-origin`, `--deep-link-repo`, `--deep-link-last-fetch` and `--deep-link-cwd-b64`, which mark its origin, the repository the link named, the time of the last fetch and the working folder. | chunk-ht86dyvc.js: "new wi("--deep-link-origin","Signal that this session was launched from a deep link"" | in |
| **R8** | `/ide` lists the editors that run the integration for this workspace, connects to the chosen one and shows the connection's status; `/ide open` offers the editors with the extension, or says that none was found; Ryuzi's own editor extension comes in the host phase (product-parity/D17, ADR 0076). | chunk-apeq4vjx.js: "name:"ide",description:"Manage IDE integrations and show status",argumentHint:"[open]"" | deferred: server and web-app phase |
| **R9** | the `--ide` option, the `autoConnectIde` preference, `CLAUDE_CODE_AUTO_CONNECT_IDE`, `CLAUDE_CODE_SSE_PORT` and a start in a supported editor's terminal connect to the editor at start when exactly one valid editor is available, and `CLAUDE_CODE_AUTO_CONNECT_IDE` set false turns that off (ADR 0076). | chunk-ht86dyvc.js: ".option("--ide","Automatically connect to IDE on startup if exactly one valid IDE is available""; chunk-brc4am3v.js: "if(r.CLAUDE_CODE_AUTO_CONNECT_IDE===!1)return!1" | deferred: server and web-app phase |
| **R10** | Started from a supported editor's terminal, the reference installs its editor extension, unless `autoInstallIdeExtension` is off or `CLAUDE_CODE_IDE_SKIP_AUTO_INSTALL` is set (ADR 0076). | chunk-brc4am3v.js: "if(r.CLAUDE_CODE_IDE_SKIP_AUTO_INSTALL)return"CLAUDE_CODE_IDE_SKIP_AUTO_INSTALL is set"" | deferred: server and web-app phase |
| **R11** | An editor is found through the lock files its extension writes under the profile, checked against the workspace folder, the editor's terminal and the host address, which `CLAUDE_CODE_IDE_HOST_OVERRIDE`, `CLAUDE_CODE_IDE_SKIP_VALID_CHECK` and `FORCE_CODE_TERMINAL` change (ADR 0076). | chunk-brc4am3v.js: "let P=C.replace(".lock","");return{workspaceFolders:o,port:parseInt(P),pid:s,ideName:u" | deferred: server and web-app phase |
| **R12** | While an editor is connected, the reference announces itself to it, shows a proposed file edit as a diff in the editor when `diffTool` is `auto`, closes those diffs, and reads the editor's diagnostics (ADR 0076). | chunk-9mrg4cy5.js: "if(_e().diffTool!=="auto")return null"; chunk-brc4am3v.js: "await e.notification({method:"ide_connected",params:{pid:process.pid}})" | deferred: server and web-app phase |
| **R13** | `/desktop` (alias `/app`) continues the current Session in the vendor's desktop app, and the `--desktop` option opens it there instead of the terminal, with `--continue` or `--resume` choosing the Session; Ryuzi's own desktop app comes in the host phase (product-parity/D17, ADR 0076). | chunk-apeq4vjx.js: "name:"desktop",aliases:["app"],description:"Continue the current session in Claude Desktop""; chunk-ht86dyvc.js: ".option("--desktop","Open in the Claude Desktop app instead of the terminal" | deferred: server and web-app phase |
| **R14** | Run inside the desktop app, the reference reads the variables that app sets (its version, the hosted desktop marker, its connectors, skills and plugin folders, skill switches and plugin install frames, the cards and result order it draws, diffs it draws itself, short temporary folders, notifications, attachments by path, the editor's co-delivery and the side chat) and changes its behaviour for that host (ADR 0076). | chunk-gw03y702.js: "CLAUDE_CODE_DESKTOP_APP_VERSION:()=>wR"; chunk-jr8btpsj.js: "case"claude-desktop":return r.CLAUDE_CODE_HOST_SHORT_SCRATCHPAD" | deferred: server and web-app phase |
| **R15** | On Linux a deep link opens the terminal program that `TERMINAL` names, else `x-terminal-emulator`, else the first known terminal found, and logs that none was detected when there is none; on macOS it opens a known terminal app or Terminal.app; it waits for the further platforms (product-parity/D16). | chunk-x2q84p4s.js: "async function A(){let n=r.TERMINAL;if(n){let e=await op(n);"; chunk-x2q84p4s.js: "if(!e)return t("No terminal emulator detected",{level:"error"}),!1" | deferred: further platforms phase |
| **R16** | SSH connections of the desktop app (`sshConfigs`, `sshHostCommands`) and the `CLAUDE_SSH_*` variables of its remote helper; they wait for Ryuzi's own desktop app (product-parity/D17, ADR 0076). | chunk-w5hzhzjk.js: ",sshConfigs:()=>P(u({id:n().describe("Unique identifier for this SSH config. Used to match configs across" | deferred: server and web-app phase |
| **R17** | The hidden subcommands that the vendor's editor extension and desktop app run: `edit-memory-settings` applies one memory-settings edit read from stdin, and `worktree-hook` runs the WorktreeCreate or WorktreeRemove hooks and reports JSON; they wait for Ryuzi's own editor extension and desktop app (product-parity/D17, ADR 0076). | chunk-gj0z18zb.js: ".command("edit-memory-settings",{hidden:!0}).allowExcessArguments(!1).description("Apply one memory-settings e" | deferred: server and web-app phase |
| **R18** | A deep link with the action `install-plugin` opens a Session in the home folder with `/plugin install` for the link's plugin and marketplace filled in but not sent; a link whose names do not pass the checks gives the recorded error and status 1. | chunk-by2mydwv.js: "return V6t(o),{action:"install-plugin",plugin:d,marketplace:o}"; chunk-ze0wt04w.js: "return`/plugin install ${n} --marketplace ${e}`" | in |
| **R19** | An interactive Session that starts in a clone of a GitHub repository writes the clone's folder under `githubRepoPaths` in the global state file, the newest first, which a link's `repo` reads. | chunk-pg6h4z18.js: "t("Not in a GitHub repository, skipping path mapping update")" | in |

Acceptance examples:

- R1: Given a Session with two assistant replies, when the user runs `/copy 3`, then the reference's message for an N past the last reply is shown and the clipboard is unchanged.
- R1: Given a Session with no assistant reply, when the user runs `/copy`, then `No assistant message to copy` is shown and nothing is written to the clipboard or to a file.
- R3: Given no native clipboard and no tmux, when `/copy` runs, then the text is sent as an OSC 52 sequence, written to the temporary file, and the notice names OSC 52 and the file.
- R5: Given `disableDeepLinkRegistration` set to `disable`, when Ryuzi starts, then no protocol handler is registered with the operating system.
- R6: Given a deep link and a terminal program that fails to start, when `--handle-uri` runs, then stderr holds the recorded "Couldn't open a terminal" message, the status is 1 and no Session is created.

Notes on the rows:

- R3 owns the copy path for every copy: `/copy` (R1), and the clipboard choice of the export dialog, whose dialog is F06's (f06/R19). The selection copy of the fullscreen renderer, and `copyOnSelect`, belong to F02 (f02/R22).
- R6 owns the deep link's `open` action and R18 its `install-plugin` action, which only fills in the command; the install is F10's. The text a link puts in the draft is drawn by F02 (f02/R51).
- R7, R9 and R13 name root options. Every root option is F01's item (the run's ownership rules), parsed by F01's parser (f01/R9); their effect is the deep link launch, the editor connection and the desktop handoff here.
- R8 to R12 use a tool server that the editor's extension provides; the tool server protocol and its transports (`sse-ide`, `ws-ide`) are F11's.
- R14 lists the variables whose effect is the desktop host's own presentation or files, and the three `CLAUDE_CODE_DESKTOP_*` skill and plugin variables, which the orchestrator gave to F13 over F10. Other variables a host sets for sign-in (F04), worktrees (F12), skills and plugins catalogs (F10), settings and trust (F09), artifacts and remote tools (F14) or the programmatic client (F11) belong to those families.

## Current state

The survey of 2026-12-17 traced 7 capabilities for F13 (notes in the run's research folder of the main checkout, `ref-f11-f13-f14.md` and its detail file): `/copy` and `/terminal-setup` partial, the others deferred.

- `/copy`, `/ide` and `/desktop` are rows of Ryuzi's command catalog (`crates/ryuzi-engine/src/domain/command.rs`); `/copy` does nothing on Enter, and `/desktop` is hidden.
- Ryuzi writes to the Windows clipboard only from the export dialog and the `/connect` sign-in screen (`crates/ryuzi-engine/src/adapters/output/process.rs`). It has no OSC 52 or tmux path and no temporary copy file.
- `--ide` and `--desktop` are in Ryuzi's root help (`apps/cli/src/adapters/input/cli/help.rs`), and the four deep link options are in its list of hidden options (`apps/cli/src/adapters/input/cli/hidden.rs`); none has an effect. Ryuzi registers no protocol handler and has no `--handle-uri`.
- No fixture records a reference behaviour of this family. The register part of this family holds no characterization entry ([research/register.md](research/register.md)); its row in the product surfaces table is in the root folder's register part.

## Constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is all 15 requirement rows and surface rows up to at least 20 rows in all (product-parity Constraints; the orchestrator's ruling for ticket 19).
- The first release is the terminal program on Windows (product-parity/D7). Local terminal and clipboard integration is in it, whole (product-parity/D9). Handing a Session to an editor or desktop host is deferred to Ryuzi's own hosts (product-parity/D17), and its measurements stay open for them (product-parity/D18).
- Identity: Ryuzi never registers the reference's protocol scheme, installs the reference's editor extension or opens the vendor's desktop app (product-parity/D1, ADR 0001).

## Approaches considered

1. **One row per observable capability, local integration `in` and host integration `deferred` (chosen).** The clipboard and deep link rows can be built and proved on Windows now, and the editor and desktop rows wait for Ryuzi's hosts with their items still traced.
2. Everything in F13 deferred as host handoff. Rejected: product-parity/D9 puts local terminal and clipboard integration in the first release, whole.
3. The desktop host's variables withdrawn as `not-copied: identity`. Rejected: product-parity/D17 delivers handing a Session to a desktop host through Ryuzi's own desktop app, so the seam is deferred, not dropped.

## Design

### Ownership in this family

- F13 lists no root option: every root option is F01's item (the run's ownership rules). R7, R9 and R13 own the effect of `--deep-link-origin`, `--deep-link-repo`, `--deep-link-last-fetch`, `--deep-link-cwd-b64`, `--ide` and `--desktop`. `--handle-uri` is not a registered option: the reference finds it in argv before the parser runs, so it is an `other` item of R6.
- `/copy` is F13's (local clipboard integration). `/terminal-setup` is F02's (f02/R63), which comes first in family order. `/chrome`, `/mobile`, `/voice` and `/remote-control` are F14's.
- The keybinding actions that copy (`selection:copy`) or open an editor (`chat:externalEditor`) are F02's: every keybinding action is F02's.
- `autoConnectIde`, `autoInstallIdeExtension`, `diffTool` and `copyFullResponse` are keys of the profile's global configuration, not of the settings schema, so they are `other` items. `copyOnSelect`, `diffSidebarOpen` and `externalEditorContext` are F02's (the screen and the composer).
- `disableDeepLinkRegistration` sits in a gated part of the settings schema whose members are written without `:()=>`, so the setting-key search does not return it. It was read, and it is F13's.
- The variables that only identify the terminal or the editor that hosts it (`CURSOR_TRACE_ID`, `VSCODE_GIT_ASKPASS_MAIN`, `TERM_PROGRAM` and the like) are F02's terminal identification (f02/R64).

### Files of the family

- `spec.md`: this file. It changes only when the reference or a decision changes.
- [ledger.md](ledger.md): one row per `in` requirement, with its state, proof or gap and ticket.
- [research/surface.md](research/surface.md): every F13 item, with its evidence and owning row, and the completeness statement.
- `research/verification.md`: the second agent's check (R10 of the docs-restructure-parity-audit spec), written before approval.

## Behaviour, edge cases and errors

- No copy happens without a user's action: `/copy`, a picker choice or the export dialog's clipboard choice. The notice names the path the reference predicts for the platform (the native clipboard on Windows, macOS and WSL outside SSH, the tmux buffer inside tmux, else OSC 52), and `none` when that is OSC 52 and no sequence was written.
- The temporary copy file is transient. ADR 0015 compares only the files left after exit, so its name and folder are compared through the notice, not on disk.
- A deep link names a folder and a prompt; it never sends the prompt. A link that asks `/plugin install` to fetch a git address is refused with the recorded message.
- A protocol registration that failed for lack of permission or space is retried only after a wait, kept in a marker file; another failure is retried at the next start. No failure is shown to the user.
- With no editor or desktop app, `/ide` and `/desktop` show their status or are hidden as the reference shows them. These rows are deferred, so Ryuzi keeps its catalog rows as they are until its own hosts exist (product-parity/D40).

## Testing decisions

- The clipboard rows (R1 to R3) are observed at AS2 on conhost (ADR 0001): the notice on the screen, the OSC 52 bytes the terminal receives, and the clipboard's content read back through a synthetic clipboard, restored after the check (the old ticket's rule, kept).
- The deep link rows (R5 to R7) are observed at AS1 (argv, stderr, status) with an isolated profile and a stub terminal program on `PATH`, and at AS6 for the registration with the operating system, in a disposable user profile.
- The deferred rows are measured in the server and web-app phase, against Ryuzi's own hosts (product-parity/D18).
- This spec itself is checked by `spec.mjs check`, `make docs-check` and the verification sample.

## Rollout

The spec is approved through `spec.mjs approve` after the second agent's check and the owner's yes. Ticket 37 of the docs-restructure-parity-audit plan then cuts the family's tickets and fills the ticket cells of the ledger. Backing out: nothing outside this folder depends on it before ticket 37.

## Decision log

| # | Decision | Options | Recommended | Decided by |
|---|---|---|---|---|
| D1 | Deep links into a local terminal (R5 to R7) are local terminal integration, so they are `in` under product-parity/D9 | in under D9; deferred as host handoff | in under D9 | agent's call |
| D2 | The editor integration (R8 to R12) and the desktop handoff (R13, R14) are `deferred: server and web-app phase` under product-parity/D17, because they need Ryuzi's own editor extension and desktop app | deferred; withdrawn as identity | deferred | agent's call |
| D3 | The Linux clipboard tools (R4) are `deferred: further platforms phase` under product-parity/D16 | deferred; in | deferred | agent's call |
| D4 | `/terminal-setup` stays F02's (f02/R63), because F02 comes first in family order and its spec is approved | F02; F13 | F02 | agent's call |
| D5 | R3 owns the copy path of every copy, including the export dialog's clipboard choice; F06 owns the dialog | F13 owns the path; each caller owns its path | F13 owns the path | agent's call |
| D6 | `copyOnSelect` stays with the selection copy of F02 (f02/R22), and `copyFullResponse` is F13's (R2) | split by behaviour; both F13 | split by behaviour | agent's call |
| D7 | The env-var items of F13 are the names that hold `IDE`, `SSE_PORT`, `DESKTOP`, `HOST`, `TERMINAL`, `DISPLAY`, `CODELIVERY`, `SIDE_CHAT` or `ATTACHMENTS_BY_PATH`, read one by one; a name whose effect is another family's subject is left to that family | this filter; every name read | this filter | agent's call |
| D8 | The global configuration keys of the profile (`autoConnectIde`, `autoInstallIdeExtension`, `diffTool`, `copyFullResponse`) are `other` items, as the item kinds have no kind for them | other; setting-key | other | agent's call |
| D9 | The six root options of the family's behaviour are F01's items, and R7, R9 and R13 own their effect; replaced by D11 | F01 lists them; F13 lists them | F01 lists them | orchestrator's ruling under the owner's delegation |
| D10 | The terminal choice of a deep link on Linux and macOS, with `TERMINAL`, is R15, `deferred: further platforms phase` under product-parity/D16; R6 keeps the Windows choice | split by platform; all in R6 | split by platform | agent's call |
| D11 | The six root options `--ide`, `--desktop` and the four `--deep-link-*` options are F13's items under R9, R13 and R7, because product-parity R6 and D47 give a root option to the family of its effect (the final review of the docs-restructure-parity-audit plan); this replaces D9 | F13; F01 | F13 | agent's call |
| D12 | The `install-plugin` action of a link (R18) and the writing of `githubRepoPaths` (R19) get rows of their own: the code of 2.1.337 has both, and ticket 06 found no row for either | two rows; part of R6; none | two rows | agent's call |
| D13 | An `install-plugin` link without a marketplace fills in no marketplace, where the reference names the vendor's own, because Ryuzi contacts no marketplace of the vendor (ADR 0046) | no marketplace; the vendor's; refuse the link | no marketplace | agent's call |

## Left to the builder

- The wording of the gaps in `ledger.md`.
- How the family's tickets group the rows (ticket 37).
- The name of Ryuzi's own protocol scheme, under its identity (product-parity/D1).

## Out of scope

- The design of Ryuzi's editor extension and desktop app: the server and web-app phase.
- Browser, mobile and voice capabilities, and remotely owned Sessions: F14.
- The tool server protocol the editor extension speaks: F11.
- `/terminal-setup` and the terminal's key bindings: F02.

## Open questions

None.

## Links

- Root spec: [product-parity](../2026-12-17-product-parity/spec.md)
- Ledger: [ledger.md](ledger.md); surface list: [research/surface.md](research/surface.md)
- Register part: [research/register.md](research/register.md)
- ADRs: [0001](../../adr/0001-parity-contract.md), [0015](../../adr/0015-compare-persistent-files-not-transient-ones.md)
