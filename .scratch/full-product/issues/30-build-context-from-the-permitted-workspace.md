# P16: Build context from the permitted workspace

ID: P16

Status: ready-for-agent

Milestone: M3

Families: F07, F09

Seams: S1, S3, S4

Requires gates: D0, M1, M2

Predecessors: none

Clearance: recorded

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). The six wave 9 entries (instruction files, the system field, environment context, file mentions, the interactive Loaded rows and the varied-input inspection) are cleared on C07's fixtures and ADRs 0026, 0043 and 0044 ([P16.json](../clearances/P16.json) and the P16-*.json files beside it); the external-imports dialog stays blocked on its C07 fixture.

## Delivery

- [ ] Vary the working root, added directory, prompt source and attachment one at a time. Inspect the request at its destination; only eligible `AGENTS.md` instructions are read as project instructions.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C07](07-characterize-workspace-context.md), [C09](09-characterize-settings-and-policy.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M2.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-09, owner rulings under delegation:
  - [ADR 0043](../../../docs/adr/0043-approve-external-imports-as-the-comparator-does.md) (D41): imports from outside the workspace load when `hasAgentsMdExternalIncludesApproved` is set in Ryuzi's profile state. P16 clears both cases against `import-paths-and-cycles-print.json`; the dialog waits for C07's fixture.
  - [ADR 0044](../../../docs/adr/0044-shape-the-system-field-as-the-comparator-does.md) (D42): the system field keeps the comparator's three blocks, order, `cache_control` placement and append switch, with Ryuzi's own text. P16 proposes the first block's wording.
  - Confirmation: a child folder's `AGENTS.md` takes a child `CLAUDE.md`'s shape, a reminder after the `tool_result` and a `Loaded` row ([ADR 0026](../../../docs/adr/0026-read-agents-md-where-the-comparator-reads-claude-md.md)).
- 2026-12-10, wave 9 delivery on `p16/w9-p16-context-from-workspace` (built on `p20/w9-p20-tool-loop-approvals` at f650096, which holds `main` at c6633a9; P20's integration is pending with the owner). Clearances: [P16.json](../clearances/P16.json), [P16-system-field.json](../clearances/P16-system-field.json), [P16-environment-context.json](../clearances/P16-environment-context.json), [P16-file-mentions.json](../clearances/P16-file-mentions.json), [P16-interactive-instruction-layouts.json](../clearances/P16-interactive-instruction-layouts.json) and [P16-varied-inputs.json](../clearances/P16-varied-inputs.json).
  - Tests first: 31d5819 (tests/context.rs, ten print tests, each failing for the missing context) and 213e27c (tests/terminal_context.rs, failing at the missing Loaded row). Implementation: e11fdfa.
  - Checks at e11fdfa: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass; the pseudo-console test the_shell_sends_the_context_and_draws_a_loaded_row_after_a_read passes. The ignored pseudo-console lane under the serial lock: print, stream_json, terminal_access, terminal_composer and terminal_default_renderer pass, except queued_composer_keys ('Esc window after Ctrl+C, new draft true'), a timed composer case P16 does not touch, which failed once and passed when rerun alone under the lock; terminal_context, terminal_discovery, terminal_exit, terminal_help, terminal_live, terminal_model and terminal_shell pass in full.
  - Differential, evidence `c7f8f577-d5de-46a9-a247-4b02fa079132`, checked e11fdfa: 30 print cases, one run per side, all match after ADR 0026's name mapping (comparator sha256 checked before and after, refusing proxy 127.0.0.1:19280, git egress guard with no stub line, the same 41 Credential Manager target names before and after). The interactive entry's comparator side is the fixture's evidence `61d76d54-372c-45d8-9f7a-84536634d4bd`; it was not re-run.
  - First block of the system field (ADR 0044, P16's proposal): `Ryuzi {version}, {mode} mode.` with `{mode}` print or interactive, stable per build and mode.
  - Unverified and narrowed: the external-imports dialog (C07 fixture pending, ADR 0043); the shell's mention attachment and its `Read README.md (3 lines)` row (P04's presentation); the session-naming request; the unmeasured items each clearance lists. Raised on C07 as Measurement items: an instruction file with a mention (seen matching in c7f8f577, case h-mention-with-instructions), a child folder's file after other tools, and the remaining option-file and mention variants.