# 0028. Close M1 once the shell is usable: the draft-editing ticket, the command-and-mention discovery ticket, the native-CLI query ticket's cycle 6 and the print-result ticket's cycle 3

- Status: accepted
- Date: 2026-12-07
- Decided by: under owner delegation, as an owner ruling
- Kind: delivery scope. It changes no product behavior, so it is neither parity nor a deliberate difference.
- Deviates from reference: no
- Spec: none
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Source: D26 in the wave 5 report.

[ADR 0018](0018-show-the-model-origin-with-the-active-model.md) fixed the workspace-trust ticket's M1 scope, and it is integrated at `1dcc292`. The native-CLI query ticket and the print-result ticket had no such statement, so M1 had no definite exit. The native-CLI query ticket's delivered entries are integrated at `2846304`, `47da5da`, `3dbc9ea`, `96962f3` and `1dcc292`, and the print-result ticket's at `3dbc9ea` and `1dcc292`. The wave 5 report lists what remains for each:

- The native-CLI query ticket: wave 5's record and test follow-ups (findings 5, 6 and 9), and the hidden options' print-mode and profile results, which stay pinned.
- The print-result ticket: `--model` and the `model` setting in print mode ([ADR 0020](0020-require-a-configured-model-in-print-mode.md)), the stream-json formats, and closed stderr for its diagnostics other than `-p` with no input.

## Decision

**M1's exit.** M1 ends when the shell is usable for development. It is Complete once the draft-editing ticket, the command-and-mention discovery ticket, the native-CLI query ticket's cycle 6 and the print-result ticket's cycle 3 are integrated on `main`, on top of the workspace-trust ticket's M1 scope.

**The native-CLI query ticket's M1 scope** is its delivered entries plus cycle 6:

- Finding 6's clearance fixes. The near miss option clearance of the native-CLI query ticket, the root help clearance of the native-CLI query ticket, the help terminal identity clearance of the native-CLI query ticket and the help terminal 80x24 clearance of the native-CLI query ticket state the behavior wave 5 changed.
- `src/adapters/input/cli/hidden.rs` in the source lists of the parser clearances whose path calls it, such as the unknown option clearance of the native-CLI query ticket, the near miss option clearance of the native-CLI query ticket and the uncleared boundaries clearance of the native-CLI query ticket.
- The evidence citation for the four messages that the hidden options clearance of the native-CLI query ticket clears from the native-CLI query ticket's own differential (`ae768f8b-7487-4d71-a6e5-aa35ecf3bdf6`): `--attach-serve <session id>`'s serve-only message with exit 85, `--sdk-url`'s two reasons, and `--forward-home-settings x`'s invalid choice. The CLI-arguments characterization lists fixtures for them as open the CLI-arguments characterization work.
- Tests for the four boundaries the records pin but no test covers: `--verbose=1`, `--input-format=nope`, `-vx` and `mcp --verison`.

The hidden options' print-mode and profile results leave the native-CLI query ticket. They move to the tickets that own those features, and stay pinned (a boundary, not parity) until then.

**The print-result ticket's M1 scope** is its delivered entries plus cycle 3:

- `--model` and the `model` setting in print mode, under ADR 0020, with [ADR 0006](0006-ignore-untrusted-routing-settings-in-print-mode.md) for an untrusted workspace's setting.
- Closed stderr for its other diagnostics: the input and value errors beyond `-p` with no input, the two stream-json requirement errors and ADR 0020's no-model line.

**The stream-json formats** leave the print-result ticket and M1. `--output-format stream-json` with the `--verbose` it requires, and `--input-format stream-json`, move to M2, to the Anthropic-stream ticket (Stream an Anthropic reply). The Anthropic-stream ticket is the first M2 ticket that streams a Turn. Its contract track, the turn-streaming characterization, holds the stream-json fixtures of a streamed Turn, such as [two text deltas](../../fixtures/print/stream-json-two-deltas.json), and the CLI-arguments characterization holds the formats' argument rules. The stream-records ticket (M3) keeps what its Delivery names: the replay, partial-message and schema options, and records across end of file, malformed input and interrupted output.

Rationale: M1 exists to give development a working shell, so its exit should not wait for behavior whose subject comes later. The four native-CLI query items correct records and tests of entries already delivered. The print-result ticket's cycle 3 completes how a print run picks its Model, which ADR 0020's line already names, and gives its diagnostics the closed-stderr behavior that the native-CLI query ticket gave the parser's. Stream-json records describe a streamed Turn, which is M2's subject. Their argument errors are already delivered in M1.

## Options not chosen

None recorded.

## Consequences

- The [delivery map](../plans/README.md)'s M1 sentence and exit evidence name these steps. This decision changes no gate Status: M1 stays In progress until they are integrated.
- The native-CLI query ticket and the print-result ticket record their M1 scope. The Anthropic-stream ticket gains a Delivery item for the formats, and the CLI-arguments characterization joins its contract tracks. The stream-records ticket records the move. The register's group for print and stream records lists the Anthropic-stream ticket.
- The uncleared boundaries clearance of the print-result ticket says that the stream-records ticket owns the stream-json records. The print-result ticket's cycle 3 restates it to name the Anthropic-stream ticket. Until the Anthropic-stream ticket delivers them, the formats stay refused as that record pins.
- Review notes that the wave 5 report lists outside these items do not gate M1. Examples are the native-CLI query ticket's `--pool` stdin read in `main.rs` and its console-mode test of fixed values, and the print-result ticket's model selection in `main.rs`. They may ride in either cycle.

## Evidence

The fixtures and evidence ids this decision rests on are cited in Context, Decision and Consequences.
