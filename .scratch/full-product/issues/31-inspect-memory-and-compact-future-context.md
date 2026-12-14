# P17: Inspect memory and compact future context

ID: P17

Status: ready-for-agent

Milestone: M3

Families: F06, F07

Seams: S3, S4

Requires gates: D0, M1, M2

Predecessors: P14, P16

Clearance: recorded

Integrated: 015fabe for the scope of [P17.json](../clearances/P17.json).

Blocked by: None for the recorded entries ([P17](../clearances/P17.json)). Other entries require separate clearance.

## Delivery

- [x] Compare the next request before/after compaction and after restart. Workspace files and transfer restrictions remain intact; another workspace's memory is absent.
- [x] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C06](06-characterize-session-lifecycle.md), [C07](07-characterize-workspace-context.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P14](28-continue-a-named-session-or-keep-it-transient.md), [P16](30-build-context-from-the-permitted-workspace.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

### 2026-12-13 implementation branch

- Built on P14 at `2acdbfc` and P16 at `0337d40`, with provider changes through `5491bb9`. The comparison uses [memory and context](../../../fixtures/context/memory-and-context-120x40.json), [manual compaction](../../../fixtures/context/compact-120x40.json), [ADR 0026](../../../docs/adr/0026-read-agents-md-where-the-comparator-reads-claude-md.md) and the [journal rules](../../../docs/adr/0010-credentials-rejected-prompts-headless-consent-and-journal.md).
- [S3 and S4 checks](../../../tests/terminal_compaction.rs) on conhost with isolated workspaces and a recording Provider cover loaded sources and dismissal without dispatch, explicit token counting, two Turns followed by a custom summary request, the next request, restart and a malformed reply. Only the summary and last answer replace earlier messages on the wire. The original transcript stays on disk. The [routing check](../../../src/application/chat/tests.rs) verifies the responding Combo account and refusal after transfer confirmation until the next submitted prompt.
- The memory panel inspects the sources loaded at launch. It does not edit files, toggle automatic memory or launch a folder. The context report uses Ryuzi's own sections and tools. Anthropic API-key access uses count_tokens. Other routes show local estimates. Exact grid layout, tool-by-tool counts, count caching, automatic compaction, editor actions, subscription endpoints, Windows Terminal and a fresh comparator run remain unverified. Owner clearance and integration remain pending.

- Review follow-up on 2026-12-13. [Chat checks](../../../src/application/chat/tests.rs) separate the initial command from the protected first prompt after a transfer. An explicit context command can precede a prompt at launch or restart. It never authorizes another helper. [Classic view checks](../../../src/adapters/input/tui/tests.rs) toggle summary visibility with Ctrl+O, and the memory report now uses the loaded source path directly.

### 2026-12-13 branch acceptance

The [paired comparison](../evidence/P17.md) covers plain and instructed compaction, malformed output, empty history, restart and context inspection. The shell now keeps empty compaction local and reuses counts for unchanged sections, files and tools. The owner accepted the scope recorded in [P17](../clearances/P17.json). This supersedes the earlier pending clearance for those entries. Integration into main remains pending.

The [branch review and verification](../waves/p15-p17-p25-p29-review.md) records both review axes and the final executable checks.

### 2026-12-13 independent review follow-up

The read-only viewer now scrolls. The report uses real sections and a measured reference scale. The journal writes outstanding repairs before a manual summary and retains cancelled and stopped command rows. The paired repeat and the classic restart check supersede the earlier layout and restart notes. See [ADR 0055](../../../docs/adr/0055-keep-inspection-read-only-and-grants-explicit.md), the [checks and limitations](../evidence/P17.md) and the [branch report](../waves/p15-p17-p25-p29-follow-up.md). Integration remains pending.

### 2026-12-13 recheck of 7e2ccc4

The [recheck](../waves/p15-p17-p25-p29-recheck.md) covers R2, R3 and the unanswered-prompt case of R7. The [P17 results](../evidence/P17.md) include a home-relative selector row under a long test root, the reference scale, deferred counts and the new journal assertion.
- 2026-12-14, The context report counts offered tool definitions and lists still-deferred tools. Compaction keeps the discovered tools and records earlier tool calls in the summary in sorted, unique order, as exercised by `fixtures/context/tool-search-persistence-120x40.json` and `fixtures/context/tool-search-120x40.json`. Live Provider counts remain unverified. Ryuzi drops discoveries on `/clear` as for a new Session. That behavior was not measured on the comparator.
