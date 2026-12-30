# 0047. Keep the command menu's fuzzy index, with its provenance note and notice entry

- Status: accepted
- Date: 2026-12-09
- Decided by: under owner delegation, as an owner ruling
- Kind: process, a decision on source provenance. It changes no behavior, so it is neither parity nor a deliberate difference.
- Deviates from reference: no
- Spec: none
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Source: the owner question on `crates/ryuzi-engine/src/domain/fuzzy.rs`, raised as finding 10 of the wave 7 report and carried by the wave 8 report.

Command discovery's `crates/ryuzi-engine/src/domain/fuzzy.rs` ranks the command menu as the comparator does ([filter and help](../../tests/fixtures/discovery/filter-and-help.json), [aliases](../../tests/fixtures/discovery/aliases.json); the filter-and-aliases clearance). Its module docs carry a provenance note: it was written to reproduce the comparator's ranking, from the fixtures and a static reading of the comparator's own matcher, whose search steps it follows (the window narrowing, the bit order of the error rows and the scoring loop). That matcher is the comparator's bundled code, not Fuse.js. It holds no Fuse.js source or notice, but it scores as Fuse.js (Apache-2.0) does. [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md) lists Fuse.js under "Behavior matched", because no Fuse.js code was used or adapted.

## Decision

**Keep it.** `crates/ryuzi-engine/src/domain/fuzzy.rs` stays as it is, with its provenance note and its THIRD_PARTY_NOTICES.md entry. No command-discovery cycle rewrites it.

Rationale: the menu's order is observable behavior that the fixtures compare. A module that follows the same steps gives the same order on inputs the fixtures do not cover, where a rewrite from the measured cases alone could drift. The module is Ryuzi's own Rust, written to a behavior. It is not a copy of the bundled code. Its note and the notice entry say where the behavior came from, which is what [CONTRIBUTING](../../CONTRIBUTING.md) asks for.

## Options not chosen

The question was whether to keep the module, or to have a command-discovery cycle rewrite it from the measured ranking alone.

## Consequences

- The note and the notice entry stay true only while the module follows behavior and not code. A change to `fuzzy.rs` keeps them accurate, and any code adapted from a third party would move to "Adapted code" with its license notice.
- The delivery map's wave 7 note on `fuzzy.rs` points here, and its open question is closed.

## Evidence

None recorded.
