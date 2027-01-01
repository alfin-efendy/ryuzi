---
id: f08-actions-and-tools/28
type: story
title: "A change to a protected file asks first"
status: ready-for-agent
blocked_by: []
covers: [R59]
areas: [permission/protected-files]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: A change to a protected file asks first

## Outcome

A Write, an Edit or a file command of Bash that would change the settings, the hooks and skills, the git folder, a shell start file or another protected file asks a person, also in acceptEdits and behind a rule that allows every edit. Demo path: start the shell in acceptEdits, let the Model write `.git/hooks/pre-commit`, and see the question.

## Why

Ryuzi writes these files of the workspace without a question in acceptEdits, and with the allow rule `Edit`: `.ryuzi/settings.json`, `.git/config`, `.git/hooks/pre-commit`, `.vscode/settings.json`, `.mcp.json` and `.bashrc`. Most of them can start a program later, so one allowed edit can run code. Ryuzi knows a short list of them only behind a PreToolUse hook's allow (`PROTECTED_NAMES` in `crates/ryuzi-engine/src/domain/permission/hook_paths.rs`), which `tests/fixtures/extensions/pretooluse-allow-protected-inside-print.json` records. Spec: f08-actions-and-tools R59.

Static reading of 2.1.337, which the recording confirms or corrects (`chunk-jr8btpsj.js`, the lists `dcs`, `W_i` and `Xu`): about 40 file names, among them `.gitconfig`, `.gitmodules`, `.bashrc`, `.profile`, `.envrc`, `.npmrc`, `.mcp.json`, `.claude.json`, `.pre-commit-config.yaml` and `lefthook.yml`; the folders `.git`, `.vscode`, `.idea`, `.claude`, `.husky`, `.cargo`, `.devcontainer`, `.yarn` and `.mvn`; and `.config/git` and parts of `.docker`. The text is "Claude requested permissions to edit <path> which is a sensitive file.", and for the settings folder "Claude requested permissions to write to <path>, but you haven't granted it yet."

What later versions changed:

- 2.1.339: edits to a plugin that was loaded from a local marketplace folder ask first in the default mode and in acceptEdits.
- 2.1.346: `cp` and `sed` no longer ask for permission to edit files in skill, agent, command and `--plugin-dir` folders when they only read them.

## Interfaces

Consumes (exists at this ticket's base):
- The list of protected names and their kinds, and the refusal behind a hook's allow (`crates/ryuzi-engine/src/domain/permission/hook_paths.rs`, existing).
- The file prompts of Write, Edit and NotebookEdit, and the targets of Bash's file commands (existing).
- The folders of the loaded plugins and of their marketplaces (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/authorization/protected-files-print.json. A Write and an Edit of one file of each kind above, of `.env`, of a file of a plugin from a local marketplace folder and of one from `--plugin-dir` are called in the default mode, acceptEdits, bypassPermissions and `dontAsk`, with no rule, with the allow rule `Edit` and with an allow rule that names the file's folder. In acceptEdits, `cp`, `mv`, `rm`, `sed -i` and a redirection change such a file, and `cp` and `sed -n` only read one. Each case records whether the file changed, the result text and `permission_denials`. A command that really runs is recorded outside the harness sandbox, as `TASK-HEADER.md` describes. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 The same build is recorded as tests/fixtures/authorization/protected-files-120x40.json: the prompt for a settings file, for `.git/config` and for a plugin's file, with each choice taken and the settings files after it. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC3 Given each file-tool case of AC1, then Ryuzi asks, refuses or writes as recorded, and the text is the recorded one with Ryuzi's names. `.ryuzi` and `.ryuzi.json` take the place of `.claude` and `.claude.json` (ADR 0004, ADR 0005), and `.claude` stays protected beside them, as it is behind a hook today. Verify: a test at the print seam compares the fixture, and a table test holds every name of the list.
- [ ] AC4 Given each Bash case of AC1, then the command that changes a protected file asks, and the one that only reads it is decided as any other read. Verify: a test at the print seam compares the fixture.
- [ ] AC5 Given the prompt of AC2, then its rows and its choices equal the recording, and a choice that the reference does not offer there, such as a lasting one, is not offered. Verify: a test at the shell seam compares the fixture.
- [ ] AC6 Given a plugin from a local marketplace folder, then an edit of its files asks in the default mode and in acceptEdits. Verify: a test at the print seam compares the fixture.
- [ ] AC7 One list serves the file tools, Bash and the hook's allow. Verify: the tests of `tests/fixtures/extensions/pretooluse-allow-protected-inside-print.json` and `tests/fixtures/extensions/pretooluse-allow-protected-outside-print.json` stay green, and no second list of names is in the code.
- [ ] AC8 The ledger row of R59 has the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs against the mock Provider, and the shell in a pseudo-console at 120x40 with keys in, and the cell grid, the requests and the Session journal out.

## Edge cases to pin

- A spelling that Windows opens as the same file: another case, a trailing dot or space, a short name, a stream (`.git::$DATA`).
- A protected file reached through a link, and the link itself.
- The running Session's own plan file and memory files, which the reference leaves out of this rule.
- A sub-agent's edit, which asks or is refused as its Session's mode says (R41).

## Scope

Owns: permission/protected-files.
Touches shared: the decision of an edit and of Bash's file commands, which 26, 27 and 29 also change.
Out of scope: shortcuts and system files of Windows (29), the deny and ask rules of the user (F09), restricted mode (f09-settings-and-policy/38), and auto mode (25).

## Open questions

None.
