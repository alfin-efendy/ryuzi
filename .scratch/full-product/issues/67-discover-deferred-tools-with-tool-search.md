# P53: Discover deferred tools with ToolSearch

ID: P53

Status: needs-triage

Milestone: M4

Families: F05, F08, F09

Seams: S1, S3, S4

Requires gates: D0, M2

Predecessors: P20

Clearance: pending

Integrated: pending

Blocked by: [P20](34-approve-or-deny-a-particular-action.md) and accepted comparator contracts for each mode under [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

Discover the tools available to the current Session while keeping discovery separate from permission to run a call.

- [ ] Compare the initial tool inventory, deferred names, keyword searches and select: lookups. Include a limit, ties, multiple names, duplicates, unknown names and no matches.
- [ ] Inspect the correlated search result and the next request for the exact tool references and schemas. Compare direct calls before discovery with calls after discovery, including WebFetch when P25 is present.
- [ ] Change policy or remove a contribution. An unavailable or stale result must not grant an Action. A peer inventory change also requires P31 and C11 evidence.

Contract tracks: [C05](05-characterize-turn-streaming-and-interruption.md), [C08](08-characterize-action-authorization.md), [C09](09-characterize-settings-and-policy.md). Compare at the [approved seams](../spec.md#testing-decisions-acceptance-seams) and record remaining gaps in the [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-13. Initial scope from the rewrite request and a static reading of the 2.1.337 reference. Verify the tool surface, inputs and negative paths with project-owned fixtures before clearance.
- 2026-12-14. A live test by the owner showed that the tools built as deferred (NotebookEdit, WebFetch, WebSearch) never reached a Model, since nothing loads a deferred tool before this ticket is delivered. Until then the three are offered directly ([ADR 0056](../../../docs/adr/0056-offer-deferred-tools-directly-until-tool-search-exists.md)). Delivering this ticket puts the deferral back in the same change and adds a check that a request from a real launch path offers or announces every tool a Model may call. The owner asked for this ticket to come next.
- 2026-12-14, the comparator's ToolSearch requests, results and screens are recorded in `fixtures/context/tool-search-select-print.json`, `fixtures/context/tool-search-queries-print.json`, `fixtures/context/tool-search-120x40.json`, `fixtures/context/tool-search-persistence-120x40.json` and `fixtures/context/tool-search-switches-print.json` (evidence `727c8742-0359-4eaa-b297-74e782f36636`). The cases cover announcements, lookups, deferred schemas in later requests, permission rules, resume, compaction and switches. A discovered WebFetch still needs a grant. Ryuzi continues to offer the built deferred tools directly. ToolSearch delivery remains open, along with MCP tools, real `/context` counts, cancelled-call results, the recognized-endpoint fallback, the text form, additional modes and switches, and repeated runs. In a live print run of the comparator on 2026-12-14, with a signed-in account, low effort and customizations off (evidence `fa1ba0e6-9fa2-48c3-9644-a9b5e87a8daa`), the first request offered 28 tools: Task, Bash, CronCreate, CronDelete, CronList, DesignSync, Edit, EnterWorktree, ExitWorktree, Glob, Grep, ListAgents, McpTaskCheck, Monitor, NotebookEdit, PowerShell, PushNotification, Read, RemoteTrigger, ReportFindings, ScheduleWakeup, SendMessage, Skill, TaskStop, ToolSearch, WebSearch, Workflow, Write. This is the service's answer for that account and day. The offline captures offer fewer tools. No decision follows from this observation yet.
- 2026-12-14, ToolSearch announces available NotebookEdit, WebFetch and WebSearch and loads matched definitions for later requests under ADR 0058. A hit is a `<functions>` text result, and the next request offers the definitions in its ordinary tool list. Keyword search, exact names, `select:`, the ask question, persistence and the direct-offer switches are covered by `fixtures/context/tool-search-queries-print.json`, `fixtures/context/tool-search-select-print.json`, `fixtures/context/tool-search-120x40.json`, `fixtures/context/tool-search-persistence-120x40.json` and `fixtures/context/tool-search-switches-print.json`. The 44 rows in `fixtures/context/tool-search-inputs-print.json` (evidence `1a419d0c-4654-4f73-8182-4ca06ea3c5d5`) have 35 comparable cases. Nine contain only tools Ryuzi does not offer. Discovery grants nothing.
  - A later deny leaves the earlier hit in the conversation, removes its definition from requests and refuses calls of the tool. The deferred announcement stays fixed within the Turn. Search scores Ryuzi's descriptions, so `+notebook +edit_mode` finds nothing.
  - Duplicate call IDs remain an open issue and can make a reopen count another tool's result as a hit. A late ToolSearch deny can still return an already-offered definition, a cancellation while waiting for the journal can still record a hit, and a hit reopened under a deny stays unloaded after the deny is removed. A complete write followed by failed sync is suspected to replay the hit. The 44-row replay can miss stray text inside a hit. Quitting after a rewind before a new prompt reopens the earlier history with its hits.
  - MCP and other unavailable tools, live Provider behavior and real context counts, comparator runs of the text form and `/clear`, the recognized-endpoint fallback, additional modes and switches, and repeated comparisons remain open or unverified. Local TLS and WebFetch socket failures remain unverified.

- 2026-12-14, In one live print run on each of two Providers, ToolSearch loaded NotebookEdit, the request carrying its definition was accepted and the reply completed, observations outside the fixtures.

- 2026-12-16, Measured on the comparator: evidence `1d956e57` shows that with tool search off by `ENABLE_TOOL_SEARCH=false`, by `--disallowedTools ToolSearch`, by a deny rule or by a Model without tool search, the comparator puts the server's tools into the first request's tools, last and grouped by server in configuration order, and the call reaches the server; when not allowed, the call is refused with the permission text and listed in the denials, and with auto it first counts tokens. Ryuzi offers server tools only through ToolSearch, so they vanish there and the comparator's direct offer is absent in Ryuzi.
