# Close M1 once the shell is usable: P03, P04, P01's cycle 6 and P05's cycle 3

Accepted 2026-12-07 under owner delegation, as an owner ruling. Source: D26 in the [wave 5 report](../../.scratch/full-product/waves/w5.md#decisions). Kind: delivery scope. It changes no product behavior, so it is neither parity nor a deliberate difference.

[ADR 0018](0018-show-the-model-origin-with-the-active-model.md) fixed P02's M1 scope, and it is integrated at `1dcc292`. [P01](../../.scratch/full-product/issues/16-query-the-native-cli.md) and [P05](../../.scratch/full-product/issues/20-read-and-emit-a-single-print-result.md) had no such statement, so M1 had no definite exit. P01's delivered entries are integrated at `2846304`, `47da5da`, `3dbc9ea`, `96962f3` and `1dcc292`, and P05's at `3dbc9ea` and `1dcc292`. The wave 5 report lists what remains for each:

- P01: wave 5's record and test follow-ups (findings 5, 6 and 9), and the hidden options' print-mode and profile results, which stay pinned.
- P05: `--model` and the `model` setting in print mode ([ADR 0020](0020-require-a-configured-model-in-print-mode.md)), the stream-json formats, and closed stderr for its diagnostics other than `-p` with no input.

**M1's exit.** M1 ends when the shell is usable for development. It is Complete once P03, P04, P01's cycle 6 and P05's cycle 3 are integrated on `main`, on top of P02's M1 scope.

**P01's M1 scope** is its delivered entries plus cycle 6:

- Finding 6's clearance fixes. `P01-near-miss-option.json`, `P01-root-help.json`, `P01-help-terminal-identity.json` and `P01-help-terminal-80x24.json` state the behavior wave 5 changed.
- `src/adapters/input/cli/hidden.rs` in the source lists of the parser clearances whose path calls it, such as `P01-unknown-option.json`, `P01-near-miss-option.json` and `P01-uncleared-boundaries.json`.
- The evidence citation for the four messages that `P01-hidden-options.json` clears from P01's own differential (`ae768f8b-7487-4d71-a6e5-aa35ecf3bdf6`): `--attach-serve <session id>`'s serve-only message with exit 85, `--sdk-url`'s two reasons, and `--forward-home-settings x`'s invalid choice. [Ticket 01](../../.scratch/full-product/issues/01-characterize-cli-arguments-and-pipes.md) lists fixtures for them as open C01 work.
- Tests for the four boundaries the records pin but no test covers: `--verbose=1`, `--input-format=nope`, `-vx` and `mcp --verison`.

The hidden options' print-mode and profile results leave P01. They move to the tickets that own those features, and stay pinned (a boundary, not parity) until then.

**P05's M1 scope** is its delivered entries plus cycle 3:

- `--model` and the `model` setting in print mode, under ADR 0020, with [ADR 0006](0006-ignore-untrusted-routing-settings-in-print-mode.md) for an untrusted workspace's setting.
- Closed stderr for its other diagnostics: the input and value errors beyond `-p` with no input, the two stream-json requirement errors and ADR 0020's no-model line.

**The stream-json formats** leave P05 and M1. `--output-format stream-json` with the `--verbose` it requires, and `--input-format stream-json`, move to M2, to [P08](../../.scratch/full-product/issues/22-stream-an-anthropic-reply.md) (Stream an Anthropic reply). P08 is the first M2 ticket that streams a Turn. Its contract track C05 holds the stream-json fixtures of a streamed Turn, such as [two text deltas](../../fixtures/print/stream-json-two-deltas.json), and C01 holds the formats' argument rules. [P18](../../.scratch/full-product/issues/32-read-and-write-ordered-stream-records.md) (M3) keeps what its Delivery names: the replay, partial-message and schema options, and records across end of file, malformed input and interrupted output.

Rationale: M1 exists to give development a working shell, so its exit should not wait for behavior whose subject comes later. The four P01 items correct records and tests of entries already delivered. P05's cycle 3 completes how a print run picks its Model, which ADR 0020's line already names, and gives its diagnostics the closed-stderr behavior that P01 gave the parser's. Stream-json records describe a streamed Turn, which is M2's subject. Their argument errors are already delivered in M1.

## Consequences

- The [delivery map](../../plans/README.md)'s M1 sentence and exit evidence name these steps. This decision changes no gate Status: M1 stays In progress until they are integrated.
- Tickets 16 and 20 record their M1 scope. [Ticket 22](../../.scratch/full-product/issues/22-stream-an-anthropic-reply.md) gains a Delivery item for the formats, and C01 joins its contract tracks. [Ticket 32](../../.scratch/full-product/issues/32-read-and-write-ordered-stream-records.md) records the move. The register's group for print and stream records lists P08.
- `P05-uncleared-boundaries.json` says that P18 owns the stream-json records. P05's cycle 3 restates it to name P08. Until P08 delivers them, the formats stay refused as that record pins.
- Review notes that the wave 5 report lists outside these items do not gate M1. Examples are P01's `--pool` stdin read in `main.rs` and its console-mode test of fixed values, and P05's model selection in `main.rs`. They may ride in either cycle.
