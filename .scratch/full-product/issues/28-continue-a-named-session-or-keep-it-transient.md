# P14: Continue a named Session, or keep it transient

ID: P14

Status: ready-for-agent

Milestone: M3

Families: F06

Seams: S4

Requires gates: D0, M1, M2

Predecessors: P13

Clearance: recorded

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md); P13 is integrated (0337d40). Wave 10's entries are cleared under owner delegation (2026-12-12) against C06's fixtures and ADRs 0007, 0008, 0010, 0013 and 0036: [--session-id and --no-session-persistence](../clearances/P14.json), [named Sessions](../clearances/P14-named-sessions.json), [the exit's resume hint](../clearances/P14-exit-resume-hint.json), [each Turn's Provider-qualified Model](../clearances/P14-turn-route.json) and [the Session store port and --continue](../clearances/P14-resume-picker-and-continue.json) (partial: the picker is not built). Still blocked: the resume picker and /resume; the report of a damaged tail, whose form no fixture or ADR states; the shell's action on a reopened route, which would change Model resolution (the owner's, ADR 0036); --fork-session (P15).

## Delivery

- [ ] Create two Sessions, list and resume the selected one after restart, retaining route restrictions. A no-persistence run is absent after restart; a damaged tail is reported rather than silently dropped as success.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C06](06-characterize-session-lifecycle.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P13](27-recover-a-session-without-repeating-an-action.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-12, wave 10 (workflow under owner delegation), on `p14/w10-p14-named-sessions-resume-picker` from `main` at `83ec7f1`. Tests first at `70c72c1` (`tests/sessions.rs`: five tests failing as expected, the options refused as unsupported and the prompt record naming no Model); the Session store port, the print options, the title, the route and the exit hint at `112f27e`.
  - Checks at `112f27e`: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass (503 unit tests; `sessions` 13). Timing-bound tui tests (retry countdowns) failed once each under a loaded machine and passed alone and on the rerun.
  - Differential, evidence `417c1930-2616-4887-a64c-a3b776dcc523`, a check of `112f27e` (release build), one fresh profile per side under the probe discipline (the comparator's pin checked before and after; refusing proxy 127.0.0.1:19230 with nothing listening; the git egress stub logged nothing; 41 Credential Manager targets unchanged; no redaction needed): batches sessionid (print-session-id steps 1-4, 6, 7), nopersist (print-no-persistence steps 1-4) and title (print-resume-by-title steps 1-8, 10-12) matched on every step: exit code, stderr, JSON result text, session ID relation, request count and the last request's messages, and the journal names each side kept.
  - Unverified or not delivered, with reasons in the clearances: the resume picker and /resume (not built; interactive `--resume` without a value stays unsupported); the exit hint's ConPTY differential (unit-tested against the fixtures' rows only); interactive launches 4 and 5 on a terminal; the damaged-tail report (no stated form; print mode stays silent as the comparator is); the shell's use of a reopened route (the owner's, ADR 0036); AI titles (ADR 0007, a deliberate difference); print-session-id step 5 (--fork-session, P15).
