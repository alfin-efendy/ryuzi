# P17: Inspect memory and compact future context

ID: P17

Status: ready-for-agent

Milestone: M3

Families: F06, F07

Seams: S3, S4

Requires gates: D0, M1, M2

Predecessors: P14, P16

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P14: Continue a named Session, or keep it transient](28-continue-a-named-session-or-keep-it-transient.md); [P16: Build context from the permitted workspace](30-build-context-from-the-permitted-workspace.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Compare the next request before/after compaction and after restart. Workspace files and transfer restrictions remain intact; another workspace's memory is absent.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C06](06-characterize-session-lifecycle.md), [C07](07-characterize-workspace-context.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P14](28-continue-a-named-session-or-keep-it-transient.md), [P16](30-build-context-from-the-permitted-workspace.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

### 2026-12-13 implementation branch

- Built on P14 at `2acdbfc` and P16 at `0337d40`, with provider changes through `5491bb9`. The comparison uses [memory and context](../../../fixtures/context/memory-and-context-120x40.json), [manual compaction](../../../fixtures/context/compact-120x40.json), [ADR 0026](../../../docs/adr/0026-read-agents-md-where-the-comparator-reads-claude-md.md) and the [journal rules](../../../docs/adr/0010-credentials-rejected-prompts-headless-consent-and-journal.md).
- [S3 and S4 checks](../../../tests/terminal_compaction.rs) on conhost with isolated workspaces and a recording Provider cover loaded sources and dismissal without dispatch, explicit token counting, two Turns followed by a custom summary request, the next request, restart and a malformed reply. Only the summary and last answer replace earlier messages on the wire. The original transcript stays on disk. The [routing check](../../../src/application/chat/tests.rs) verifies the responding Combo account and refusal after transfer confirmation until the next submitted prompt.
- The memory panel inspects the sources loaded at launch. It does not edit files, toggle automatic memory or launch a folder. The context report uses Ryuzi's own sections and tools. Anthropic API-key access uses count_tokens. Other routes show local estimates. Exact grid layout, tool-by-tool counts, count caching, automatic compaction, editor actions, subscription endpoints, Windows Terminal and a fresh comparator run remain unverified. Owner clearance and integration remain pending.

- Review follow-up on 2026-12-13. [Chat checks](../../../src/application/chat/tests.rs) separate the initial command from the protected first prompt after a transfer. An explicit context command can precede a prompt at launch or restart. It never authorizes another helper. [Classic view checks](../../../src/adapters/input/tui/tests.rs) toggle summary visibility with Ctrl+O, and the memory report now uses the loaded source path directly.
