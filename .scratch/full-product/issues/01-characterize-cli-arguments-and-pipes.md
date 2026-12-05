# C01: Characterize CLI arguments and pipes

ID: C01

Status: ready-for-agent

Milestone: M0

Families: F01

Seams: S1

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: pending

Blocked by: [D0 approval](../../../plans/README.md).

## Measurement

Invoke a CLI option without its required value; expand to positional inputs, aliases, help and pipe/format combinations.

- [x] [Missing model value](../../../fixtures/cli/missing-model-value.json) is characterized twice in separate fresh profiles with piped EOF.
- [x] [Root help](../../../fixtures/cli/root-help.json) and [root version](../../../fixtures/cli/root-version.json) each repeat byte-for-byte at piped EOF. Neither left entries in the observed workspace, profile or temporary directories. Help advertises public signatures; their effects are separate cases.
- [ ] Characterize the remaining entries, recording both output channels, status and EOF behavior.
- [ ] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
