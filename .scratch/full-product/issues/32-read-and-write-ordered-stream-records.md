# P18: Read and write ordered stream records

ID: P18

Status: ready-for-agent

Milestone: M3

Families: F01, F11

Seams: S1, S5

Requires gates: D0, M1, M2

Predecessors: P14, P05

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P14: Continue a named Session, or keep it transient](28-continue-a-named-session-or-keep-it-transient.md); [P05: Read and emit a single print result](20-read-and-emit-a-single-print-result.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Pipe a supported input stream and replay/partial/schema option through the real command. Correlate accepted records and terminal status across EOF, malformed input and interrupted output. The stream-json formats themselves are [P08](22-stream-an-anthropic-reply.md)'s, in M2 ([ADR 0028](../../../docs/adr/0028-close-m1-with-p01-cycle-6-and-p05-cycle-3.md)); this entry builds its options on them.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C01](01-characterize-cli-arguments-and-pipes.md), [C11](11-characterize-peer-and-control-protocols.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P14](28-continue-a-named-session-or-keep-it-transient.md), [P05](20-read-and-emit-a-single-print-result.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-14, Record input uses print's Session setup with the parsed stream-json options. Ryuzi reads the input to EOF before the first Turn. Exact replay of `fixtures/print/stream-json-input-batching.json` is due for batches of three and five, blank lines, CRLF, slash commands, arrivals during a reply and late malformed input. A positional prompt on terminal stdin is dropped. `--include-partial-messages` is still refused, and its partial and interrupted output fixtures await replay.
