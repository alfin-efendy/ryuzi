# 0086. Resolve IANA time zones with jiff and a bundled database

- Status: accepted
- Date: 2026-12-20
- Decided by: the orchestrator under the owner's delegation
- Kind: architecture, time zone conversion for terminal clocks
- Deviates from reference: no
- Spec: f02-terminal-interaction/R23
- Amends: none
- Amended by: none
- Superseded by: none

## Context

The reference accepts an IANA name in `timeZone`. An unknown name falls back to the system time zone. Ryuzi recognises only UTC and Asia/Jakarta and uses a fixed offset for Jakarta. Other valid names silently show local time in both the detailed transcript and the completion row.

The host used to record the clocks had the same offset as Jakarta. That comparison cannot distinguish a working lookup from a local fallback.

## Decision

Use `jiff` with its bundled time zone database. Resolve the configured zone for the instant being displayed before applying `timeFormat`. Keep the system default for missing or unknown names and the UTC override for `24-hour-utc`. Both clocks use the same conversion.

Bundle the rules so a named zone works offline without depending on the zones installed on the user's machine.

## Options not chosen

- Keep the two special cases. A fixed offset cannot follow seasonal changes in a zone such as Europe/Dublin.
- Use the Windows time zone API. That would tie the lookup to the host and require another implementation on other platforms.

## Consequences

The orchestrator fetches the dependencies before [ticket 73](../specs/2026-12-18-f02-terminal-interaction/tickets/73-iana-time-zones.md) starts. The implementer checks the selected release's manifest, documentation and notices, identifies the features and measures the size cost. If the bundled database cannot be carried, return the ticket for a decision before adding the dependency.

The build carries the zone data. Updates to the rules require updating the bundled data and checking the clock tests.

## Evidence

- `chunk-w5hzhzjk.js`, `timeZone`, gives UTC and Europe/Dublin as examples and specifies the system fallback.
- [Message timestamps](../../tests/fixtures/terminal/message-timestamps-120x40.json), `variants` and `coverage`, records the clocks and the host-zone limitation.
- [Transcript preferences](../../crates/ryuzi-engine/src/adapters/output/settings/transcript.rs), `Preferences::at`, contains the two special cases. [R23](../specs/2026-12-18-f02-terminal-interaction/ledger.md) records the gap.
