# P13: Recover a Session without repeating an Action

ID: P13

Status: ready-for-agent

Milestone: M3

Families: F06

Seams: S4

Requires gates: D0, M1, M2

Predecessors: none

Clearance: recorded

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). Wave 9's six entries are cleared under owner delegation (2026-12-09) against C06's wave 5 and wave 8 fixtures and ADRs 0010, 0015 and 0027: [durable records](../clearances/P13.json), [reopen with the outcome unknown](../clearances/P13-reopen-unknown-outcome.json), [a torn last record](../clearances/P13-torn-record.json), [the exclusive writer](../clearances/P13-exclusive-writer.json), [Esc and reopen](../clearances/P13-esc-and-reopen.json) (its tool-call half; the held-stream half is unverified) and [the reopen paths](../clearances/P13-reopen-paths.json). The branch builds on P20 (`p20/w9-p20-tool-loop-approvals`), whose integration is pending with the owner.

## Delivery

- [ ] Define when a durable start/result is recorded and how exclusive ownership changes. With a counted harmless effect, terminate between start and result. Reopen with the valid prefix and outcome unknown; no automatic replay. A stale writer cannot append.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C06](06-characterize-session-lifecycle.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M2; writer-handoff and crash contract before format freeze.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-10, wave 9 (workflow under owner delegation), on `p13/w9-p13-recover-without-repeat`, built on `p20/w9-p20-tool-loop-approvals` at `f650096` (P20's integration is pending with the owner; `main` at `c6633a9` was already its ancestor). Tests first at `f29211d` (`tests/sessions.rs`, failing as expected: no journal, and `-c`/`--resume` refused as unsupported); the journal, reopening, the exclusive writer and the reopen paths at `1a50458`; the lock-removal retry at `2d87237`; the tool-use interruption kept without its LF at `5fe7404`, after the differential found it.
  - Checks at `5fe7404`: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass (382 unit tests; `cli_*` 28, `print` 27, `sessions` 8, `stream_json` 21, `tool_loop` 17). The print and stream-json tests that asserted an untouched profile now set aside exactly one Session journal (`tests/common/mod.rs`, `without_journal`), print-create's contract. Pseudo-console lane (`-- --ignored`, one test at a time): `terminal_access` 7, `terminal_composer` 8 and `terminal_default_renderer` 13 passed on the working tree that became `1a50458`; the run held the serial lock until another node took it as stale, and was stopped then. `terminal_discovery`, `terminal_exit`, `terminal_help`, `terminal_model` and `terminal_shell` reran at `5fe7404` under the lock and passed: 15, 6, 11, 5 and 13 tests.
  - Differential, evidence `3cc1f419-b4cc-491a-b920-69a12d728110`, one run per side under the probe discipline (the comparator's pin checked before and after; refusing proxy at the node's assigned port with nothing listening; the git egress stub logged nothing; 41 Credential Manager targets unchanged). Print batches `print-b1` at `1a50458` and `print-b3` at `5fe7404`, with `print-b2` at `1a50458` for the overlapping writers: create, continue, resume and its four refusals, the two fresh-profile refusals, both killed-Action orders and the four torn cases match in exit status, stderr bytes, the JSON result, session naming, request messages, the counted effect and the kept prefix and torn bytes; the concurrent writers differ as ADR 0010 decides. Interactive batches `tty-b1` at `2d87237` and `tty-b2` at `5fe7404` (killtty, and esctool's tool-call half): the reopened screens match on rows 5 to 34 and the requests match; `tty-b1` found the interruption marker's LF, fixed in `5fe7404`. The clearances record each case and what differs as narrowed.
  - Unverified or not delivered, with reasons in the clearances: Esc during a held stream (the shell's stream interrupt is not built on this base); the exit's 'Resume this session with:' rows (raised for P14); the Provider-qualified Model of each Turn in the journal, which keeping a reopened Session's route needs (P14's delivery item; no reopen can cross Providers in this build); the comparator's private records, `memory/` folder and global configuration; a waiting second writer instead of a refusal (an interpretation of ADR 0010 left for review); the live rows of launch 1 while the Action runs (P20's: its gerund turns only the first verb of 'Count and wait', and its command rows lack the elapsed time and line count). Raised for C06 as an open Measurement item: the reopened form of a call refused at the prompt, print `-c` over a shell Session, and interactive `--resume` of an unknown UUID.