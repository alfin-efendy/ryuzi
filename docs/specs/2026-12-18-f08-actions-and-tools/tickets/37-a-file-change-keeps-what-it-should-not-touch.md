---
id: f08-actions-and-tools/37
type: story
title: "A file change keeps what it should not touch"
status: ready-for-agent
blocked_by: []
covers: [R12, R13, R16]
areas: [tools/file-changes]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 37: A file change keeps what it should not touch

## Outcome

An Edit keeps the line ending of every line it does not change, a notebook edit never hits another cell than the Model meant, and a save that fails leaves the old file whole. Demo path: edit one line of a file that mixes CRLF and LF, and see one changed line in `git diff`.

## Why

Spec: f08-actions-and-tools R12, R13, R16.

- Mixed line ends. Ryuzi copied the older rule: when CRLF outnumbers LF in the first 4096 units, it writes CRLF at every line (`EditText` in `crates/ryuzi-engine/src/application/tools/permission_check.rs`). 2.1.339 mended "Edit rewriting every line ending in files that mix CRLF and LF".
- Cells without IDs. Read names such a cell by its position, `cell-3`, and NotebookEdit looks the position up in the notebook as it is then (`position` in `crates/ryuzi-engine/src/domain/notebook.rs`). After a delete or an insert, `cell-3` is another cell. 2.1.347 mended "Claude deleting or overwriting the wrong cells in Jupyter notebooks whose cells have no IDs".
- A failed save. Write and Edit open the file, empty it and then write (`fs::write` in `crates/ryuzi-engine/src/adapters/output/tools.rs`), so a full disk or a share that refuses the content leaves an empty file. 2.1.354 mended it for a share over sshfs: the save fails and the old file is kept. Ryuzi does so for every file system.

## Interfaces

Consumes (exists at this ticket's base):
- The change that a Write, an Edit or a NotebookEdit proposes, and the state of the files the Session read (existing).
- `Effects::replace`, which writes beside the file and takes its place (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/authorization/file-changes-print.json. Files with CRLF, LF and both, with either in the majority, get an Edit of one line, of a block that spans both kinds, with a CRLF in `new_string`, and with `replace_all`. A notebook without IDs gets two edits in one reply (a delete and then a replace, an insert and then a delete) and the same in two replies with no Read between, and one notebook has a cell whose real ID is `cell-2`. Each case records the bytes, the result texts and the requests. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given each Edit of a mixed file, then the bytes equal the recording, and every line that the Edit did not touch keeps its own line ending. Verify: a test at the print seam compares the bytes.
- [ ] AC3 Given a notebook without IDs and an earlier change of its cells, then the next edit by position changes the recorded cell or is refused with the recorded text, and no cell changes that the Model did not name from its last Read. Verify: a test at the print seam compares the notebook.
- [ ] AC4 Given a target that cannot take the new content, such as a full disk, then the call fails with the system's error, the file holds its old bytes, and no file is left beside it. Verify: a test of the file effects with a writer that fails half way.
- [ ] AC5 Given a target that is a link, a file with another name's hard link, a read-only file or a file with its own permissions, then a successful save leaves the link and the permissions as they were. Verify: a test of the file effects for each.
- [ ] AC6 The ledger rows of R12, R13 and R16 have the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk. The failing target is a test of the file effects.

## Edge cases to pin

- An @-mention of some lines of a file does not count as a Read of it in Ryuzi, so it cannot hide a change that the user made since. The reference had that fault until 2.1.354; keep a test for it.
- A Read that the user stops leaves no state, so a later Write of a notebook is still refused.

## Scope

Owns: tools/file-changes.
Touches shared: none.
Out of scope: what a reopened Session knows of the files it had read (f06-sessions-and-history/26), what Read returns (05), the diff of a change, and file checkpoints (18).

## Hints (may be stale)

The older rule is pinned by `edit_text_counts_line_ends_in_the_first_4096_units` and by the notebook code's own `crlf`. Both follow the source of 2.1.337 and not a recording.

## Open questions

None.
