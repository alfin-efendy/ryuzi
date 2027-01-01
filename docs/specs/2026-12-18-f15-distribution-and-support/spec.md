---
title: "F15 Distribution and support: install, update and channels, the diagnosis command, import and purge, and platform certification"
spec_id: f15-distribution-and-support
status: approved
size: standard
created: 2026-12-18
approved: "2026-12-18 by alfin-efendy (delegated to Claude)"
approved_digest: "sha256:de311d1cbc1eaec02704375695417663fa64a6a71a2a60120b816010a3537d69"
language: id
published: []
tickets: ""
tracker: ""
tracker_epic: ""
---

# F15 Distribution and support: install, update and channels, the diagnosis command, import and purge, and platform certification

## Summary

This family spec lists every capability of Claude Code 2.1.337 (the reference) that the root spec `product-parity` places in F15: installing the executable, updating it and its release channels, the version limits an organization sets, the diagnosis command and its report, the release notes, importing configuration and purging a project's data, and the certification of each platform. Each capability is one requirement row with its reference evidence and its scope. The state of each row and its proof live in [ledger.md](ledger.md), and every reference item of the family is listed with its owning row in [research/surface.md](research/surface.md). Agents are the main readers.

## Intent and success

The family's story, from the root spec: "As an operator, I can install, diagnose, update and remove the application without losing unrelated data." Its distinguishing observation: "Test clean install, a rejected update with the old version still runnable, a redacted support report, and explicit scope for data removal on a disposable profile."

The owner's words on the rewrite (2026-12-17): "tetap fokus kita rewrite claude code 1:1 dengan perbedaan hanya di provider yang agnostic".

Most of this family's reference surface is out of the first release by the owner's rulings of 2026-12-16 (product-parity/D11 to D16): install and update in a minimal form, a small diagnosis command, import, purge and uninstall after the first release, and further platforms after the Windows certification. The rows say which part each ruling keeps.

- **SC1** An agent picks any row of `research/surface.md`, finds its requirement in this file, and, for a requirement whose scope is `in`, finds its state, proof or gap in `ledger.md`.
- **SC2** `spec.mjs check` passes on this file, and `make docs-check` reports no failure for this folder other than the open ticket cells of `ledger.md` (until the family's tickets exist) and the old ids and paths of the register part.

## Goals, non-goals, anti-goals

- Goal: every F15 item that the extraction method of the root spec returns is owned by one row here.
- Goal: an operator can tell from the ledger which parts of the diagnosis report and of the first-release install Ryuzi has today.
- Non-goal: closing a gap or measuring the reference again. No fixture records an F15 behaviour of the reference, so the open rows stay `unmeasured`.
- Non-goal: the installer, the updater, import and purge themselves. The rulings defer them, and their rows say so.
- Anti-goal: a diagnosis report that prints a credential, a prompt or the conversation (product-parity/D11).
- Anti-goal: reading or changing another application's installation or profile (ADR 0001).

## Requirements

| Id | Capability | Reference evidence | Scope |
|---|---|---|---|
| **R1** | `doctor` prints a health report headed by the product's name, reading the settings files of the current directory without a trust prompt, and sends no Model request. | chunk-sk23fbq3.js: "Reads settings files in the current directory without a trust prompt."; chunk-4kzdaxvx.js: "c=["Claude Code doctor","""; product-parity/D11 | in |
| **R2** | The report lists each invalid settings entry under `Invalid settings`, as its file and path, its error and a `Suggested fix:` line where there is one; it lists each warning with its `Fix:` line under the count of warnings, and ends with `No installation issues found.` when there is no warning. A settings error is not a warning. | chunk-4kzdaxvx.js: "yellow(iy("Invalid settings",""))"; chunk-4kzdaxvx.js: "UM("No installation issues found.",""))" | in |
| **R3** | The report lists the permission rules that may not work as written. | chunk-4kzdaxvx.js: "yellow(iy("Permission rules that may not work as written",""))" | in |
| **R4** | The report names each environment variable whose value is invalid or over its limit, with the reason. | chunk-4kzdaxvx.js: "yellow(iy("Environment variables",""))" | in |
| **R5** | The report holds no credential, secret, prompt or conversation: a sensitive variable is reported only as set or not set. | chunk-4kzdaxvx.js: "NODE_EXTRA_CA_CERTS: ${C.extra_ca_certs?"set":"not set"}"; product-parity/D11 | in |
| **R6** | The report names the running version, the commit the build was made from, the platform and whether the search tool works. | chunk-4kzdaxvx.js: "Running: ${a.installationType} (${a.version})"; chunk-4kzdaxvx.js: "Search: ${a.ripgrepStatus.working?"OK":"Not working"}" | in |
| **R7** | The report's installation facts and checks: the install path, the invoked binary, the configured install method, the package manager, the auto-update state and channel, the last update attempt, several installations found, and the installation warnings that `DISABLE_INSTALLATION_CHECKS` turns off; they report on an installer and an updater that the first release does not have (product-parity/D13, product-parity/D14). The report does not wait for minutes on an npm or git that does not answer. | chunk-4kzdaxvx.js: "Config install method: ${p(a.configInstallMethod)}"; chunk-25gsfr1p.js: "if(Ie(process.env.DISABLE_INSTALLATION_CHECKS))return[]"; changelog 2.1.341: "hanging for up to 10 minutes when npm or git doesn't respond" | deferred: after the first release |
| **R8** | The report's connectivity check: a request to the sign-in host and the API host, with the HTTP status and the time of each answer; the small diagnosis form of the first release sends no request (product-parity/D11). | chunk-4kzdaxvx.js: "answered HTTP ${n.status} in ${n.elapsedMs} ms" | deferred: after the first release |
| **R9** | The report's lines on remote managed settings, fetched and cached, which Ryuzi never requests. | chunk-4kzdaxvx.js: "Managed settings (remote): ${p(NCo(h))}" | Withdrawn (2026-12-18: not-copied: vendor-hosted, ADR 0016) |
| **R10** | The report's lines on the organization's policy, the API provider the organization chose, and Remote Control, and its section on the vendor's browser extension; they wait for Ryuzi's own server (product-parity/D5, product-parity/D10, ADR 0076). | chunk-4kzdaxvx.js: "Organization policy: ${p(Vps(Kps()))}"; chunk-4kzdaxvx.js: "API provider: ${VSt(m)} (chosen by your organization)"; changelog 2.1.353: "Added a Claude in Chrome section to `claude doctor`" | deferred: server and web-app phase |
| **R11** | `/doctor` (alias `/checkup`) asks the Model to health-check the setup and fix its issues, `doctor` ends with a line pointing to it, and `DISABLE_DOCTOR_COMMAND` removes both. `/doctor prompt-audit` checks the instruction files and saved memories for rules that make the Model's writing worse. The first release has the small diagnosis form only (product-parity/D11). | chunk-q28p4etq.js: "Health-check your setup and fix issues: installation, unused extensions"; chunk-4kzdaxvx.js: "For a full setup checkup that can also fix issues, run /doctor"; changelog 2.1.354: "Improved `/doctor prompt-audit` to check saved memories and find writing-style rules" | deferred: after the first release |
| **R12** | `/heapdump` writes a dump of the process's memory to the Desktop folder; it is outside the small diagnosis form (product-parity/D11). | chunk-apeq4vjx.js: "type:"local",name:"heapdump",description:"Dump the JS heap to the Desktop;" | deferred: after the first release |
| **R13** | The first-release install is one Windows executable fetched by hand: from a clean shell with a fresh profile it answers help, version and `doctor`, without an installer, without a runtime to install first and without another assistant's installation or profile. | chunk-sk23fbq3.js: "s.command("install [target]").description("Install the Claude Code native build."; product-parity/D13 | in; Deviates: ADR 0001 |
| **R14** | `install [target]`, `install --force` and `/install` install the native build of a channel or version, with its launcher and shell integration, and report success, or exit with 130 when Ctrl+C interrupts them; the first release has no installer (product-parity/D13). | chunk-ke89sfnf.js: "children:"Claude Code successfully installed!""; chunk-ke89sfnf.js: "type:"local-jsx",name:"install",description:"Install Claude Code native build""; changelog 2.1.353: "Fixed `claude install` reporting success when interrupted with Ctrl+C (it now exits with code 130)" | deferred: after the first release |
| **R15** | `update` (alias `upgrade`) checks for a newer version and installs it, through the package manager where one installed it, refusing under `DISABLE_UPDATES`, capped by a version policy, from the configured download mirror, with its messages for a running executable and a concurrent update; the first release has no updater (product-parity/D14). | chunk-sk23fbq3.js: "s.command("update").alias("upgrade").description("Check for updates and install if available;"; chunk-4mkdnxwh.js: "Updates are disabled by your administrator. Contact your IT team to get the latest version." | deferred: after the first release |
| **R16** | The background auto-updater, its release channel and minimum version, and the variables that turn it off. An installed version stays when its channel moves back to an older release, and the line about a failed update goes once a later check succeeds. The first release has no automatic updater (product-parity/D14). | chunk-w5hzhzjk.js: "autoUpdatesChannel:()=>B(["latest","stable","rc"]).optional().describe("Release channel for auto-updates"; changelog 2.1.353: "to stay on their version when a release channel moves back"; changelog 2.1.347: "Fixed the red "Auto-update failed" line staying until you quit" | deferred: after the first release |
| **R17** | `requiredMinimumVersion` and `requiredMaximumVersion`, read from managed settings only, stop the start of a version outside the range with the recorded message; the `update`, `install` and `doctor` subcommands still run, and a limit that is not a valid version is ignored. | chunk-w5hzhzjk.js: "requiredMinimumVersion:()=>n().optional().describe("Minimum Claude Code version required to start."; chunk-0ky9nj1r.js: "Your organization requires version ${n} or older." | in |
| **R18** | `/restart` restarts the program on a newly installed version and keeps the Session; the reference enables it only on macOS and Linux and only when the vendor's flag service turns it on. | chunk-apeq4vjx.js: "type:"local",name:"restart",aliases:["update"]"; chunk-apeq4vjx.js: "var T_e="tengu_fancy_wand"" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D46) |
| **R19** | `/changelog` shows what is new since the last update and the release notes of each version, can be searched with words, and lists them as JSON with `--json`. The old name `/release-notes` still works. | chunk-apeq4vjx.js: "description:"View release notes",name:"release-notes",type:"local-jsx""; changelog 2.1.345: "Changed `/release-notes` to `/changelog`, which shows what's new since your last update"; strings 2.1.358: "Add a word to narrow the search, or --json to list them all." | in |
| **R20** | `import [source]` with its `--dry-run` and `--yes` options: where the import is not turned on, it prints that the import is not yet available in this build (product-parity/D15). | chunk-sk23fbq3.js: "s.command("import").argument("[source]","Which agent to import from (codex, gemini, cursor)")"; chunk-apeq4vjx.js: "is not yet available in this build. Run" | deferred: after the first release |
| **R21** | `purge [path]` and its old name `project purge` delete a project's data from this computer, with a dry run, a confirmation, a per-item question and every project at once (product-parity/D15). What another project shares stays and is listed, a project with a similar path is left alone, and what cannot be read or deleted is listed for deletion by hand with exit status 1. | chunk-sk23fbq3.js: "o.command("purge [path]",{hidden:g})"; chunk-sk23fbq3.js: ".option("--dry-run","List what would be deleted without deleting anything")"; changelog 2.1.345: "it now exits with status 1 and lists what to delete by hand"; changelog 2.1.353: "(it now leaves and lists them)" | deferred: after the first release |
| **R23** | Every interactive behaviour that the families compare on the inbox console host also holds on the console host that Windows Terminal brings: Ryuzi's terminal tests pass there, and where keys, pastes, the mouse or the drawing depend on the host, the reference is measured there too. A person goes through a short checklist in Windows Terminal once for each release. | chunk-8ztk2q1k.js: "!!r.WT_SESSION"; product-parity/D12; product-parity/D51 | in |
| **R24** | The entry, credential, process and packaging checks repeated per further platform (Linux, then macOS), each with its own native build (product-parity/D16). | chunk-48dbct1s.js: ""linux-x64","linux-arm64","linux-x64-musl"" | deferred: further platforms phase |
| **R25** | Internal switches of the installer, the updater and the release notes that change no behaviour a user or a script can observe: lockless updates, version locking by process id, the test deadline of a download and a development changelog address. | chunk-gw03y702.js: "ENABLE_LOCKLESS_UPDATES:()=>" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |
| **R26** | `/import` and the import of another coding agent's configuration after a preview, which only the vendor's flag service turns on. | chunk-apeq4vjx.js: "function cRt(){return S("tengu_import",!1)}"; chunk-apeq4vjx.js: "[--dry-run]",isEnabled:cRt,get isHidden(){return!cRt()}" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D46) |
| **R27** | The report warns when the shell is slow to start even without its startup files, with the measured time and a `Fix:` line. | changelog 2.1.352: "your shell is slow to start even without its startup files"; strings 2.1.358: "That command normally takes under 150 ms." | in |
| **R28** | The report's warnings that exist on macOS and Linux alone: a file-watching service that uses too much memory, sandbox paths in the Windows form, and a managed `sandbox.enabled: false` that turns off the person's own setting. | changelog 2.1.352: "when macOS's file-watching service uses too much memory"; changelog 2.1.353: "Added `claude doctor` warnings on macOS and Linux for Windows-style sandbox paths" | deferred: further platforms phase |

Acceptance examples:

- R1: Given a fresh profile and an untrusted workspace with a project settings file, when `ryuzi doctor` runs in a pipe, then it prints the report, reads the project settings file without a trust prompt, exits, and no request reaches a Provider.
- R2: Given a user settings file that is not valid JSON and no warning, when `ryuzi doctor` runs, then the report lists the file under `Invalid settings` with its error, and still ends with `No installation issues found.`, because a settings error is not a warning.
- R5: Given a user settings file that holds a synthetic secret and a Provider key in the environment, when `ryuzi doctor` runs, then neither the secret nor the key appears in stdout or stderr.
- R13: Given a GitHub Windows runner that never had Ryuzi and an empty profile folder, when the fetched executable runs `--help`, `--version` and `doctor`, then each answers and exits without a network request.
- R13: Given the release executable, when its imported DLLs are listed, then each is one that Windows itself brings.
- R17: Given managed settings with `requiredMinimumVersion` above the running version, when Ryuzi starts, then it stops with the recorded message, under Ryuzi's name, and starts no Session; `ryuzi doctor` still prints its report.
- R23: Given the console host that Windows Terminal brings, when the AS2 cases of a family run on it, then each passes as on the inbox host, or the reference differs there in the same way, or an ADR accepts the difference.

Notes on the rows:

- The `doctor` report's lines on Providers and sign-ins are F04's subject; R1 to R6 own the report's shape, its sections and what it must not print. The validity of a settings file is F09's (settings errors); R2 owns only how the report lists it.
- The record shapes that this family's behaviour writes are F01's. The control subtype `submit_feedback` is F11's. The alias `/update` of `/restart` is an F03 item (f03 D3); `/checkup` of `/doctor` is listed here, because F03 leaves the aliases of bundled prompt commands to their families.
- `/upgrade` is F04's (the vendor's plans); the `sandbox` subcommands, `install` and `uninstall` among them, are F08's; plugin `install`, `uninstall` and `update` are F10's; `import-conversations` is F06's.
- Help and version are F01's. R13 owns the clean install around them.
- `/feedback`, `/bug`, `CLAUDE_CODE_SEND_FEEDBACK`, `DISABLE_BUG_COMMAND` and `DISABLE_FEEDBACK_COMMAND` send to the vendor's services and are F14's (the run's ownership ruling of 2026-12-18); the diagnosis command stays F15's. Their former row is removed, and its number is not reused.
- `/restart` (R18) and `/import` (R26) are enabled only by the vendor's flag service (`tengu_fancy_wand`, `tengu_import`), so they are withdrawn under product-parity/D46. The `import` subcommand's answer without the flag is what a user reaches, and R20 keeps it.

## Current state

The survey of 2026-12-17 traced 95 capabilities over F01 and F15 (notes in the run's research folder of the main checkout, `ref-f01-f15.md` and its detail file). For F15:

- `ryuzi doctor` prints a short fixed report of Ryuzi's own design (`apps/cli/src/adapters/input/cli/doctor.rs`): the settings files, each Provider's sign-in, the terminal and a problem count, with no path and no request, exit 1 when a problem is found. It skips the project settings of an untrusted workspace, where the reference reads them without a trust prompt. `apps/cli/tests/cli_doctor.rs` pins it.
- `ryuzi install`, `ryuzi update` and `ryuzi upgrade` refuse with one line that says the executable is fetched and replaced by hand, exit 1 (`apps/cli/src/main.rs`, `apps/cli/tests/cli_root.rs`). No ADR records these lines; they follow the rulings product-parity/D13 and product-parity/D14.
- `/changelog` does not exist in Ryuzi yet. `/release-notes` and `/heapdump` are in its command list (`crates/ryuzi-engine/src/domain/command.rs`), and neither has its panel or its effect.
- Ryuzi has no import, no purge, no `/doctor` prompt and no `/restart`. It accepts `requiredMinimumVersion` and `requiredMaximumVersion` as known setting keys (`crates/ryuzi-engine/src/adapters/output/settings.rs`) without acting on them.
- No fixture or evidence folder records an F15 behaviour of the reference. The AS2 comparisons of every family run on conhost until the Windows Terminal certification (ADR 0001, product-parity/D33, product-parity/D51).
- The register part of this family, [research/register.md](research/register.md), holds no characterization entry. The old interaction contract has no F15 part.

## Constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family covers every requirement row (research/verification.md).
- Ryuzi's names replace the reference's where it names itself, its profile or its files (ADR 0001, ADR 0004). `DISABLE_AUTOUPDATER` is a generic name that ADR 0004 keeps unchanged.
- The first-release scope: install by hand (product-parity/D13), replacement by hand with no automatic updater (product-parity/D14), a diagnosis command in a small form that discloses no data (product-parity/D11), import, purge and uninstall after the first release (product-parity/D15), the Windows Terminal certification whole (product-parity/D12), on the console host that Windows Terminal brings and with a checklist for its window (product-parity/D51), and further platforms after it (product-parity/D16).

## Approaches considered

1. **The doctor report split by section, and each deferred feature as one row (chosen).** The sections that need no installer, updater, network or vendor service (R1 to R6) are the small form of D11 and are `in`; the installer, the updater, import and purge are one deferred row each, with every option and variable listed in the surface list.
2. The whole reference report `in`. Rejected: D11 chose a small form over the reference's full report, and its installation facts report on an installer and an updater that D13 and D14 leave out.
3. The whole report deferred, with only Ryuzi's own report. Rejected: D11 keeps a diagnosis command in the first release, and the parity rule (product-parity/D3) asks that what it shows follows the reference.

## Design

### Ownership in this family

- F15 lists no root option: none of the reference's root options has install, update, diagnosis or purge as its effect. Its options are those of its subcommands, written `<subcommand path> <flag>` (product-parity/D45).
- F15's subcommands are `doctor`, `install`, `update`, `import`, `purge`, `project` and `project purge`. The `sandbox` subcommands are F08's, the plugin subcommands F10's, `import-conversations` F06's.
- The setting keys and environment variables of this family are those whose behaviour is installing, updating, the release channel, the version limits, and the diagnosis command (D6). `requiredMinimumVersion` and `requiredMaximumVersion` are F15's although only managed settings set them, because their effect is the version that may start; F09 owns managed settings as a source.
- Every message subtype is F01's, every control subtype F11's, and every keybinding action F02's. No hook event and no tool is F15's.

### Files of the family

- `spec.md`: this file. It changes only when the reference or a decision changes.
- [ledger.md](ledger.md): one row per `in` requirement, with its state, proof or gap and ticket.
- [research/surface.md](research/surface.md): every F15 item, with its evidence and owning row, and the completeness statement.
- `research/verification.md`: the second agent's check of every row (R10 of the docs-restructure-parity-audit spec), written before approval.

## Behaviour, edge cases and errors

- A report section with nothing to say is left out, as in the reference; only the closing line is always present.
- A first-release `install`, `update` or `upgrade` answers that the executable is fetched or replaced by hand, until a ticket delivers R14 or R15 after the first release. That line is Ryuzi's own until an ADR records it.
- A version limit from a settings file that is not managed is ignored, as the reference ignores it.
- A fixture that records a case no Ryuzi test compares leaves its row `partial` or `measured`, with the fixture named in the gap.

## Testing decisions

- The seams are AS1 for `doctor`, the install and the version limits (the executable with argv, pipes and a fresh profile), AS6 for the clean install on a GitHub Windows runner, and AS2 on the console host that Windows Terminal brings for the certification.
- A `doctor` case also asserts that no request reaches a recording Provider and that a synthetic secret is absent from both streams.
- This spec itself is checked by `spec.mjs check`, `make docs-check` and the verification sample.

## Rollout

The spec is approved through `spec.mjs approve` after the second agent's check and the owner's yes. Ticket 39 of the docs-restructure-parity-audit plan then cuts the family's tickets and fills the ticket cells of the ledger. Backing out: nothing outside this folder depends on it before ticket 39.

## Decision log

| # | Decision | Options | Recommended | Decided by |
|---|---|---|---|---|
| D1 | The small diagnosis form of product-parity/D11 is the report's sections that need no installer, updater, network or vendor service: the header, invalid settings, permission rule warnings, environment variables, the version, platform and search lines, and the closing line (R1 to R6) | these sections; Ryuzi's own report only; the full report | these sections | agent's call |
| D2 | The installation facts of the report (R7) wait with the installer and the updater, after the first release, under product-parity/D13 and product-parity/D14 | deferred; in | deferred | agent's call |
| D3 | The connectivity check (R8), `/doctor` (R11) and `/heapdump` (R12) are outside the small form, so `deferred: after the first release` under product-parity/D11 | deferred; in | deferred | agent's call |
| D4 | The report's remote managed settings lines (R9) are withdrawn under ADR 0016, and its organization and Remote Control lines (R10) wait for Ryuzi's server under product-parity/D5 and product-parity/D10 | withdrawn and deferred; all deferred | withdrawn and deferred | agent's call |
| D5 | The reference's installer, updater, auto-updater, import and purge (R14 to R16, R20, R21) are `deferred: after the first release`: product-parity/D22 names that phase for D15's work, and the installer and updater that D13 and D14 leave out of the first release wait in the same phase | after the first release; not-copied | after the first release | agent's call |
| D6 | The env-var items of F15 are chosen from the names of the two env-var searches by the word filter of research/surface.md ("Completeness"); a hit whose code serves another family's subject is left to it | a word filter, hits read; every name read | a word filter, hits read | agent's call |
| D7 | `/feedback`, `/bug` and their variables are F14's, which owns the vendor's services, and F15 does not list them; their former row is removed and its number not reused (the run's ownership ruling of 2026-12-18) | F14; F15 withdrawn | F14 | agent's call |
| D8 | `/restart` (R18) is F15's, because it restarts on a newly installed version, and is withdrawn under product-parity/D46, because only the vendor's flag `tengu_fancy_wand` enables it, on macOS and Linux only | F15 withdrawn; F15 deferred to further platforms; F06 | F15 withdrawn | agent's call |
| D9 | The import itself and `/import`, which only the vendor's flag `tengu_import` enables, are withdrawn under product-parity/D46 (R26); the `import` subcommand's answer without the flag, which every user reaches, is deferred under product-parity/D15 (R20) | split; all deferred under D15 | split | agent's call |
| D10 | The version limits of managed settings (R17) are `in`, because a managed settings file is local and in the first release (ADR 0016 keeps file-based managed settings) | in; deferred with the updater | in | agent's call |
| D11 | The first-release install (R13) is `in; Deviates: ADR 0001`, because it is one executable under Ryuzi's own identity in place of the reference's installer | in with the deviation; own | in with the deviation | agent's call |
| D12 | The changelog up to 2.1.358 changes seven rows (2027-01-01, product-parity/D50): R19 becomes `/changelog`, and the deferred rows R7, R10, R11, R14, R16 and R21 say what their phase builds now | change the rows; keep them as 2.1.337 had them | change the rows | agent's call |
| D13 | The slow shell is a warning of the first release (R27), because it needs no installer, network or vendor service, which is the line that D1 draws. The warnings that exist on macOS and Linux alone wait for those platforms (R28) | in and deferred; all deferred with R7 | in and deferred | agent's call |
| D14 | The certification of R23 follows product-parity/D51: the console host that Windows Terminal brings, driven by the capture tool, is the proof, and a person goes through a short checklist in Windows Terminal once for each release. The ticket for a program that drives the window (07) is cancelled (owner, 2027-01-01) | the console host and a checklist; a program that drives the window | the console host and a checklist | user |
| D15 | The clean Windows of R13 is a GitHub Windows runner with an isolated profile folder. A runner has the Visual C++ runtime, so the run cannot show that it is missing, and a check of the executable's imported DLLs is added (owner, 2027-01-01) | a GitHub runner; Windows Sandbox; an account that a person prepares | a GitHub runner | user |
| D16 | The reference is measured on both console hosts for the cases in which the host takes part (keys, pastes, the mouse, wide characters, colours, narrow and resized windows, scrollback), for one case of every other fixture folder, and for each test of Ryuzi that gives another result there. For the rest, a test of Ryuzi that passes on both hosts against one fixture is the proof, because what a host changes are the keys and the cells, and those cases cover them | these cases; every recorded case again | these cases | agent's call |
| D17 | The C and C++ runtimes are linked into the executable, because R13 promises one file without an installer, and today's release does not start without them | linked in; a note that the user installs the runtime | linked in | agent's call |

## Left to the builder

- The wording of the gaps in `ledger.md`.
- How the family's tickets group the rows (ticket 39).
- The text of Ryuzi's release notes (R19), which are Ryuzi's own.

## Out of scope

- Settings files, their sources and errors, managed policy and trust: F09. R2 and R17 own only what the report and the version limits do with them.
- Providers, sign-in and quota: F04.
- The command menu, its aliases and the not-available answer of hosted commands: F03.
- Telemetry and error reporting to the vendor (`DISABLE_ERROR_REPORTING` and its kin): left to the family that reads them (research/surface.md, "Not reached").

## Open questions

None.

## Links

- Root spec: [product-parity](../2026-12-17-product-parity/spec.md)
- Ledger: [ledger.md](ledger.md); surface list: [research/surface.md](research/surface.md)
- Register part: [research/register.md](research/register.md)
- ADRs: [0001](../../adr/0001-parity-contract.md), [0004](../../adr/0004-own-profile-and-environment-namespace.md), [0016](../../adr/0016-no-remote-managed-settings-or-policy-requests.md), [0038](../../adr/0038-keep-hidden-commands-hidden-and-report-hosted-ones-unavailable.md)
