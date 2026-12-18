---
id: f09-settings-and-policy/12
type: story
title: "Bash rule forms match compound commands, pipes, $( ) and wildcards as recorded"
status: ready-for-agent
blocked_by: []
covers: [R16]
areas: [permissions/rules-bash]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: Bash rule forms match compound commands, pipes, $( ) and wildcards as recorded

## Outcome

Bash rules decide `;` and `||` commands, pipes, `$( )` and wildcards in any position as the recording shows. Demo path: run each case of the two groups below in print mode against the mock Provider, and compare the decision, the tool result and the files left on disk.

## Why

The groups `compound operators` and `wildcard positions` of `permission-rule-forms-more-print.json` are compared by no test. Spec: f09-settings-and-policy R16.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the eight cases of the group `compound operators` of `tests/fixtures/settings/permission-rule-forms-more-print.json`, when a print run with `--output-format json` calls the one queued Bash command, then:
  - the command runs when every part of a `;`, `||` or `|` command is allowed, and `echo c09 | tee c09-t.txt` returns `c09` and creates `c09-t.txt`;
  - a `;` command with a part that no rule allows runs neither part, and its result is the recorded approval text for that part (`bashNeedsApproval`);
  - a `||` command with a denied part is denied whole with `Permission to use Bash with command <the whole command> has been denied.`;
  - a pipe with a part that no rule allows returns `This Bash command contains multiple operations. The following part requires approval: tee c09-t.txt`;
  - a command with `$( )` returns `A nested command in this command can't be checked before it runs`, also when a rule allows every part;
  - in every case the exit status is 0, stderr is empty, stdout holds the result `Mock reply.`, the provider got one request more than there are queued calls, every refusal is an `is_error` result listed in `permission_denials`, and the directories and files made are those the case names.
  Verify: a test at the print seam runs the eight cases and compares each result, each file and the exit status with the fixture. The only substitution is `Claude Code` to `Ryuzi` in `bashNeedsApproval`, which is a short functional result that ADR 0025 keeps with ADR 0003's identity change.
- [ ] AC2 Given the four cases of the group `wildcard positions` (`Bash(* c09-marker)`, `Bash(mkdir c09-*)`, `Bash(mkdir *-marker)` and `Bash(*)`, each with the call `mkdir c09-marker`), when the print run ends, then the command runs, the result is `(Bash completed with no output)` and `c09-marker` exists. Verify: the same test compares the four cases.
- [ ] AC3 The ledger row of R16 in `ledger.md` reads `delivered`, names the new test in its proof cell, has no gap text and keeps `f09-settings-and-policy/12` in its ticket cell. Verify: read the row; `make docs-check` prints no failure for the family folder, and `make docs-index` has been run and its `index.md` committed.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Edge cases to pin

- The `||` case runs only its first part when both are allowed: only `c09-a` is created, because the shell skips the second part.

## Scope

Owns: permissions/rules-bash.
Touches shared: none.
Out of scope: the group `command line against a settings deny` of the same fixture (11), the prompt that asks (F08), and the file-tool groups of the same fixture (13).

## Hints (may be stale)

The sibling test is `print_bash_and_edit_rule_forms_decide_as_measured` in `apps/cli/tests/tool_loop.rs`, which compares `permission-rule-forms-print.json` and maps the product name with `ryuzi_text`. The new test may follow it.

## Open questions

None.
