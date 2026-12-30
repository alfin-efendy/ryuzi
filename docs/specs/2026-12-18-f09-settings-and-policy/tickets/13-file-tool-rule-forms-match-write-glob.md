---
id: f09-settings-and-policy/13
type: story
title: "File-tool rule forms match Write, Glob and Grep as recorded"
status: ready-for-agent
blocked_by: []
covers: [R17]
areas: [permissions/rules-files]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: File-tool rule forms match Write, Glob and Grep as recorded

## Outcome

Edit rules decide Write and NotebookEdit, Read rules decide Glob and Grep outside the workspace, and a Read deny leaves the denied files out of Glob and Grep results, as the recording shows. A `Write(...)` or `NotebookEdit(...)` rule with a path neither allows nor denies, and nothing warns about it in print mode. Demo path: run each case of the four groups below in print mode against the mock Provider, and compare the decision, the tool result and the files.

## Why

The groups `Write`, `NotebookEdit`, `Glob and Grep outside the workspace` and `Glob and Grep with a Read deny` of `permission-rule-forms-more-print.json` are compared by no test. The NotebookEdit group is part of R17 (Edit rules decide NotebookEdit), and `print_notebook_edit_rules` compares another fixture. Spec: f09-settings-and-policy R17.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the seven cases of the group `Write` and the four of the group `NotebookEdit` of `tests/fixtures/settings/permission-rule-forms-more-print.json`, when a print run with `--output-format json` calls the tool, then:
  - a rule `Write(src/**)` or `NotebookEdit(nb/**)` neither allows nor denies, in the user file and as `--allowedTools`, and the call gets the recorded text (`writeNotGranted` or `notebookNotGranted`) with nothing created or changed;
  - a rule `Edit(src/**)`, `Edit(nb/**)` or the bare tool name allows the call (`writeDone`, `notebookDone`), and the `Edit(src/new.txt)` deny wins over the `Edit(src/**)` allow (`pathDenied`);
  - stderr is empty in every case, which means no notice names an unmatched `Write` or `NotebookEdit` rule.
  Verify: a test at the print seam runs the eleven cases and compares each tool result, each file and stderr with the fixture, after `Claude requested` becomes `Ryuzi requested` in the not-granted texts (ADR 0003 and ADR 0025: short functional results keep their words, and only the product name changes).
- [ ] AC2 Given the six cases of the group `Glob and Grep outside the workspace`, when a print run calls Glob or Grep on `{home}\outside`, then the call runs only under a `Read(~/outside/**)` allow rule (`globOutside` or `grepOutside`), and without a rule or with a `Glob(~/outside/**)` or `Grep(~/outside/**)` allow rule the result is `readOutsideNotGranted`. Verify: the same test compares the six cases.
- [ ] AC3 Given the four cases of the group `Glob and Grep with a Read deny` and the user deny rule `Read(secret/**)`, when a print run calls Glob or Grep on the workspace, then `secret\data.txt` is left out of the results, the result is not an error, and the call is not listed in `permission_denials`. When Glob is called on the folder `secret` itself, then the result is `Permission to read {workspace}\secret has been denied.` and the call is listed in `permission_denials`. Verify: the same test compares the four cases.
- [ ] AC4 The ledger row of R17 in `ledger.md` reads `delivered`, names the new test in its proof cell, has no gap text and keeps `f09-settings-and-policy/13` in its ticket cell. Verify: read the row; `make docs-check` prints no failure for the family folder, and `make docs-index` has been run and its `index.md` committed.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Edge cases to pin

- A `Grep(...)` rule has no matching form in the reference either: it does not allow the call, as case `Grep, user allow 'Grep(~/outside/**)'` records.

## Scope

Owns: permissions/rules-files.
Touches shared: none.
Out of scope: the Bash groups of the same fixture (12), the group `command line against a settings deny` (11), and a start-up warning for a `Write(...)` rule, which only the shell shows (14).

## Hints (may be stale)

The sibling tests are `print_read_rule_forms_decide_as_measured`, `print_notebook_edit_rules` and `print_searches_leave_out_what_a_read_deny_rule_denies` in `apps/cli/tests/tool_loop.rs`. The reference's rule check accepts a `Write(path)` rule as valid with a warning (`chunk-w5hzhzjk.js`); the fixture shows that print mode prints none.

## Open questions

None.
