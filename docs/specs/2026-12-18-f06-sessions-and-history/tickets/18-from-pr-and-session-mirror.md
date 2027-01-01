---
id: f06-sessions-and-history/18
type: story
title: "--from-pr and --session-mirror"
status: ready-for-agent
blocked_by: []
covers: [R35, R36]
areas: [sessions/pr-and-mirror]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: --from-pr and --session-mirror

## Outcome

`--from-pr [value]` opens the Session linked to a pull request, by number or URL, or lists the linked Sessions to pick from, optionally with a search term. `--session-mirror` with `--print --output-format stream-json` writes a `transcript_mirror` record on stdout for the Session's journal entries (f01/R44). Demo path: run each against a seeded profile and compare with the fixtures.

## Why

Nothing records `--from-pr` or `--session-mirror`, and Ryuzi shows the first in help only and parses the second. f01-cli-and-print/23 leaves the `transcript_mirror` record to this ticket. Spec: f06-sessions-and-history R35, R36.

Static reading of the reference, which the recordings confirm or correct:

- A Session is linked to a pull request by a record that holds the PR number, its URL and its repository (`pr-link` in the reference's journal, chunk-apeq4vjx.js offset 465309). The reference's own record format is not copied (spec Constraints). Ryuzi keeps the same three facts in its own journal record.
- The reference writes that link itself: when a Session's Bash call creates a pull request, it takes the number, the URL and the repository from the call's output (chunk-19h2agpx.js, `linkSessionToPR`). Without this part no Session of a user would ever be found.
- `--from-pr [value]` starts an interactive session. In a launch whose output is not a terminal the reference may stop with a message that names the option, and the extra text depends on a vendor flag (chunk-ht86dyvc.js, function `Ct`). The recording decides what is printed.
- `transcript_mirror` is written only in print mode with `--output-format stream-json` and `--session-mirror`. Its shape is `{type: "transcript_mirror", filePath, entries}` and the writer is called for each appended batch of journal entries (chunk-jweyq8hm.js offset 889192). With another output format the option is ignored.
- Ryuzi keeps its own journal, so `filePath` is Ryuzi's journal file and `entries` are the journal lines that Ryuzi appended, not the reference's lines (spec Constraints, ADR 0010).

## Interfaces

Consumes (exists at this ticket's base):
- The resume picker and the reopen of a Session by ID, which `--resume` and `/resume` use (existing).
- The stream-json writer for print mode (existing, f01).
- The hidden option `--session-mirror`, which Ryuzi parses and ignores, and `--from-pr` in help (existing).

Produces:
- The `transcript_mirror` record: `{type: "transcript_mirror", filePath, entries}` on stdout, which f01-cli-and-print/23 names in its ledger rows as written here.

## Acceptance criteria

- [ ] AC1 The reference's `--from-pr` and `--session-mirror` are recorded as tests/fixtures/sessions/from-pr-120x40.json and tests/fixtures/sessions/print-session-mirror.json. The cases are (a) a shell launch on a seeded profile with Sessions linked to #12 and #34 of one repository and one unlinked Session, with `--from-pr 12`, `--from-pr` with the URL of #12, `--from-pr` without a value, `--from-pr` with a search term, and `--from-pr 99`; (b) a launch with `--from-pr` and piped output; (c) a print run with `--output-format stream-json --verbose --session-mirror` over a Turn with one tool call, with `--output-format json`, and without `--session-mirror`. The case in which a Session becomes linked while it runs needs a Bash call of a `gh` stub that prints a pull request's URL, once as the output of `gh pr create` and once of `gh pr view`, and is marked "To be run outside the sandbox" in the harness result, as `stock/TASK-HEADER.md` directs. Verify: manual: the fixtures exist and `make docs-check` accepts them, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given Sessions linked to pull requests, when `--from-pr` runs with each value form of case (a), then the Session that opens, the list and its rows, and the message for no Session equal tests/fixtures/sessions/from-pr-120x40.json, and a launch with piped output prints what case (b) records. Verify: a test at the shell seam compares case (a), and a test at the executable seam compares case (b).
- [ ] AC3 Given `--session-mirror` with `--output-format stream-json` in print mode, when a Turn writes journal entries, then stdout holds a `transcript_mirror` record with the keys `type`, `filePath` and `entries` for each appended batch, at the positions among the other records that the recording shows. `entries` equals the journal lines appended in that batch. `filePath` is the Session's journal file under the profile. Without the option or with another output format no `transcript_mirror` record is written. Verify: a test at the executable seam compares the fixture, with the profile's path replaced by a placeholder (ADR 0015).
- [ ] AC4 Given a Session whose Bash call runs `gh pr create` and prints the new pull request's URL, when the call ends, then the journal holds one record with the number, the URL and the repository, and the next launch with `--from-pr <number>` finds the Session. A command that links nothing in the recording links nothing. Verify: a test at the executable seam runs a `gh` stub, reads the journal and reopens the Session.
- [ ] AC5 The ledger rows of R35 and R36 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run and `index.md` committed. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec for print cases and the piped launch: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the Session journal, against the mock Provider. The picker and the opened Session at AS2.

## Scope

Owns: sessions/pr-and-mirror.
Touches shared: the stream-json writer (f01/R44, record shape only).
Out of scope: the keys that drive the pickers and selectors (F02), the other records on stdout (F01), a hosted lookup of pull requests, and the other rows of this family.

## Open questions

None.
