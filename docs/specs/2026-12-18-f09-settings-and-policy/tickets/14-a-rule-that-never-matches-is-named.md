---
id: f09-settings-and-policy/14
type: story
title: "A rule that never matches is named at interactive start-up"
status: ready-for-agent
blocked_by: []
covers: [R20]
areas: [permissions/rules-lint]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: A rule that never matches is named at interactive start-up

## Outcome

At interactive start-up, a deny or ask rule that can never match is named in a warning row with the rule to use instead, once per rule. The panel's six refusals of a malformed rule match the recording. Demo path: put `Write(src/**)` in the ask rules of the user settings file, start the shell, read the warning row, start it again and see no row, then open `/permissions`, enter a malformed rule and compare the frame.

## Why

Ryuzi writes no start-up warning for a rule that never matches, and `permissions-panel-rule-forms-120x40.json` is compared by no test. The reference shows the warning only interactively: print mode writes nothing (stderr is empty in `permission-rule-forms-more-print.json`). One case is recorded already: case `write-acceptEdits-write-rule` of `permission-ask-rules-modes-120x40-and-print.json` shows `⚠ Ask rule Write(src/**) never matches · use Edit(src/**)` on row 5. Spec: f09-settings-and-policy R20.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's start-up warnings for rules that never match are recorded as a new fixture under `tests/fixtures/settings/`, interactively on conhost at 120x40 against the mock Provider, with `CLAUDE_CONFIG_DIR` set (the recording sets the comparator's names, ADR 0004). The cases are:
  - one deny rule and one ask rule for each of `Write(src/**)`, `NotebookEdit(nb/**)` and `Glob(src/**)` in a settings file (the source names the target as `Edit(...)`, `Edit(...)` and `Read(...)`);
  - one deny rule and one ask rule whose content starts with the tool's own input field and a colon, such as `Bash(command:ls)`;
  - the same rules as allow rules, which show no row;
  - a second launch with the same file, to show whether the row comes back, and the profile after the first launch (the source records the shown line in `seenSecurityWarnings` of the global state file).
  Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used (2.1.337, pinned).
- [ ] AC2 Given a settings file with a rule of one recorded form, when the shell starts, then the warning row equals the recording's row, such as `⚠ Ask rule Write(src/**) never matches · use Edit(src/**)`, and it sits where the recording puts it. Rule syntax is kept (ADR 0025), so no word of the row changes. Verify: a test at the shell seam compares the rows of the new fixture and of case `write-acceptEdits-write-rule` of `permission-ask-rules-modes-120x40-and-print.json`.
- [ ] AC3 Given a row was shown for a rule, when the shell starts again with the same file, then no row shows, and the global state file `.ryuzi.json` (in `RYUZI_CONFIG_DIR` when it is set, otherwise in the home directory) holds a `seenSecurityWarnings` list with one 64-character hex entry for each row shown, at most 256 entries, as the recording shows. Given a print run with the same file, then nothing is written to stderr. Verify: a test at the shell seam and a test at the print seam compare the fixture.
- [ ] AC4 Given each of the six refusals of `tests/fixtures/settings/permissions-panel-rule-forms-120x40.json` (cases `rf-empty`, `rf-parens`, `rf-bash-empty`, `rf-read-lower`, `rf-unknown` and `rf-bash-colon-star`), when the input is typed in the Allow form and Enter is pressed, then the rows of the fixture's `ruleValidation` equal Ryuzi's rows, no settings file is written, one Escape returns to the empty Allow list and a second Escape closes the panel. Verify: a test at the shell seam compares the six cases.
- [ ] AC5 The ledger row of R20 in `ledger.md` has the new tests in its proof cell, keeps `f09-settings-and-policy/14` in its ticket cell, and has a gap that names only the case `rf-read-empty` of `permissions-panel-rule-forms-120x40.json`, which waits for the owner's answer given with this ticket's report. Verify: read the row; `make docs-check` prints no failure for the family folder, and `make docs-index` has been run and its `index.md` committed.

## Test seam

AS2 of the root spec: the shell in a pseudo-console at 120x40 on conhost, with keys in and the cell grid out. The profile file is read after the run (AS4).

## Edge cases to pin

- A `Write(src/**)` rule as an allow rule shows no row (the source's `never matches` text is built for deny and ask rules only).
- The three-row banner differs from the reference's (it names the product, its version and the Model), so the test compares the warning row and its place under the banner, not rows 1 to 3.

## Scope

Owns: permissions/rules-lint.
Touches shared: the profile's global state file (one new list).
Out of scope: the case `rf-read-empty` (`Read()` becomes `Read(*)` with a note that names the vendor), which waits for the owner's answer; the other start-up lines of the same check (`matches no tool`, notices for allow rules with a wide `*`), which no row of the spec owns; the panel's other tabs (17, 18). Case `write-acceptEdits-write-rule` is also compared by 11 for the decision of its call. Its row 5 belongs to this ticket.

## Hints (may be stale)

The reference builds the rows in `chunk-cw4tx8gp.js` (the rule advisories, function `Sgc`) and `chunk-w5hzhzjk.js` (the rule check, function `jEe`). Its seen-key is the SHA-256 hex of the rule's source name, the settings file's path and the row's text, joined by line feeds, and the list `seenSecurityWarnings` keeps the last 256 entries (`chunk-51n1d9de.js`). Ryuzi's paths differ from the reference's, so the digests differ by design: the test compares the member's presence, its length and that the second start adds nothing, not the digests.

## Open questions

None.
