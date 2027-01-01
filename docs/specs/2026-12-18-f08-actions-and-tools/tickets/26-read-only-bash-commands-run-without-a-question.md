---
id: f08-actions-and-tools/26
type: story
title: "Read-only Bash commands run without a question"
status: ready-for-agent
blocked_by: []
covers: [R8]
areas: [permission/read-only]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 26: Read-only Bash commands run without a question

## Outcome

A Bash command that only reads, such as `ls`, `cat a.txt`, `grep foo a.txt` or `git status`, runs without a question and without a rule, and a command whose reading cannot be checked still asks. Demo path: a print run in the default mode with no rule calls `ls`, and the Model gets the listing in place of a refusal.

## Why

Ryuzi asks about every command except `echo`, `sleep N` and a few recorded forms. `read_free` in `crates/ryuzi-engine/src/domain/permission/operands.rs` says that the other commands "the comparator reads as read-only are not measured". So `ls`, `pwd`, `cat a.txt` and `git status` open a prompt in the shell, and print mode and `dontAsk` refuse them. Spec: f08-actions-and-tools R8.

Static reading of 2.1.337, which the recording confirms or corrects. A command runs with the reason "Read-only command is allowed" (`chunk-mz6s318q.js`) when every part of it is a command of a fixed list with options that only read (`chunk-apeq4vjx.js`, the list `lht` and the function `eRt`). These ask in any case: a subshell, `&`, an unquoted variable expansion, a network path, an assignment of a variable outside a list, `cd` together with git, a redirection to a file other than `/dev/null`, and git in a folder that looks like a bare repository.

What later versions changed:

- 2.1.349: `git status`, `git diff` and `git log` ask first where only a folder inside the repository is trusted. Trusting the repository's top folder, or naming it with `--add-dir`, ends the questions. Auto mode does not ask. Since 2.1.352 the prompt below a home folder that is a repository names a command that lets the user trust it.
- 2.1.352: a command that sets a variable, such as `X=1; ls`, is no longer asked about, or refused with `-p`, early in a Session.
- 2.1.354: no needless question for a `cd` and then only allowed reads when a `Read` deny rule is set, nor for `$$(` that is only text. The entry names Bedrock, Vertex, Foundry and gateways; Ryuzi does it for every Provider (ADR 0106).
- 2.1.347: in an app of the Agent SDK, a read-only command with shell syntax, such as `$` or brackets, needs the app's permission or a `Bash` allow rule. The recording shows whether a plain `-p` run counts as such an app.

Names, by [ADR 0004](../../../adr/0004-own-profile-and-environment-namespace.md): `CLAUDE_CODE_DISABLE_EXPORTED_VARIABLE_PROMPT` becomes `RYUZI_DISABLE_EXPORTED_VARIABLE_PROMPT` and `CLAUDE_CODE_DISABLE_REDIRECT_DENY_RECHECK` becomes `RYUZI_DISABLE_REDIRECT_DENY_RECHECK`. Ryuzi reads neither today.

## Interfaces

Consumes (exists at this ticket's base):
- The split of a command into its parts and their readings, and the decision of each part (`decide_bash_reading` in `crates/ryuzi-engine/src/domain/permission/policy.rs`, existing).
- The check of a command's paths against the working directories and the `Read` rules (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/authorization/bash-read-only-print.json, in the default mode with no rule. The calls are: one for each command of the list above that Git Bash has on the harness's path, with no option and with one option that only reads; `find . -delete`, `sort -o out.txt a.txt`, `git branch x` and `sed -i`, which write; two reads joined by `&&`, `;` and `|`, and a read joined with a write; a redirection to `/dev/null` and to a file; `X=1; ls`; `$HOME`, brackets and `$$(` in single and in double quotes; `cd src && ls`, and `cd src && cat a.txt` with a `Read(secret/**)` deny rule; and a read outside the working directories. The reads also run under `dontAsk` and in plan mode, and two of them with each of the two variables set. Each case records whether the command ran, the result text and `permission_denials`. A command that really runs is recorded outside the harness sandbox, as `TASK-HEADER.md` describes. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 The same build is recorded as tests/fixtures/authorization/git-in-untrusted-repository-120x40.json and its print form: a Session started in a trusted folder inside a repository whose top folder is not trusted, with `git status`, `git diff`, `git log` and `git -C .. status`, and the same with the top folder trusted and with `--add-dir` naming it. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC3 Given a command that the recording runs without a question, when it is called in print mode and in the shell, then it runs without a question in Ryuzi. Given one that the recording asks about, then Ryuzi asks, or refuses in print mode with the recorded text and `Ryuzi` for `Claude` (ADR 0003). Verify: a test at the print seam and one at the shell seam compare the fixture.
- [ ] AC4 Given a `Bash` deny or ask rule that matches any part of a reading command, or a `Read` deny rule for a file it names, then the rule decides and the command does not run on the ground that it only reads. Verify: a test at the print seam with one rule of each kind.
- [ ] AC5 Given `dontAsk` and plan mode, then the reading commands run or are refused as recorded. Verify: a test at the print seam compares the fixture.
- [ ] AC6 Given a Session in a folder inside a repository that is not trusted, then the three git commands ask with the recorded facts, and they run once the top folder is trusted or added. Verify: a test at each seam compares the fixture of AC2.
- [ ] AC7 Given `RYUZI_DISABLE_EXPORTED_VARIABLE_PROMPT` or `RYUZI_DISABLE_REDIRECT_DENY_RECHECK`, then the decisions equal the recording made with the reference's names, and the `CLAUDE_` names change nothing. Verify: a test at the print seam, and a unit test for the `CLAUDE_` names.
- [ ] AC8 The ledger row of R8 has the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs against the mock Provider, and the shell in a pseudo-console at 120x40 with keys in, and the cell grid, the requests and the Session journal out. The decision of a command is a pure function, so most cases are also a table test of the permission domain.

## Edge cases to pin

- A program with the name of a listed command that lies in the working folder (`./ls`).
- A command with more parts or characters than the reference analyses: the recording of a command over its limit decides.
- `find` with `-prune` and `-delete` is refused on macOS and Linux since 2.1.353. That part waits for the further platforms phase.

## Scope

Owns: permission/read-only.
Touches shared: the Bash decision of the permission domain, which 27 and 28 also change.
Out of scope: removals (27), protected files (28), PowerShell's own list (11), and auto mode (25).

## Hints (may be stale)

`only_reads` in `crates/ryuzi-engine/src/domain/permission/command_class.rs` already tells a reading command for the file diff. It answers "surely changes no file" and knows nothing of a program that an option starts, so it is a start and not the list.

## Open questions

None.
