# P25: Allow a scoped network tool operation

ID: P25

Status: ready-for-agent

Milestone: M4

Families: F08, F09

Seams: S1, S4

Requires gates: D0, M2

Predecessors: P20

Clearance: recorded

Integrated: pending

Blocked by: None for the recorded entries ([P25-interactive-webfetch](../clearances/P25-interactive-webfetch.json), [P25-web-search](../clearances/P25-web-search.json), [P25](../clearances/P25.json)). Other entries require separate clearance.

## Delivery

- [x] Compare explicitly approved WebSearch in print and the shell, including refusal, cancellation and saved rules. The earlier comparison used the hosted request. ADR 0057's service dispatch is checked with loopback. See the [comparison](../evidence/P25-web-search.md) and [ADR 0053](../../../docs/adr/0053-require-explicit-permission-for-anthropic-web-search.md).
- [x] A fixture receiver sees only the authorized request. A denied or changed destination receives nothing and an incomplete response exceeding its deadline is an error.
- [x] Compare the recorded print WebFetch entry and its negative paths at [S1 and S4](../spec.md#testing-decisions-acceptance-seams). The [paired report](../waves/p25-webfetch-differential.md) records remaining differences and unverified conditions.

Contract tracks: [C08](08-characterize-action-authorization.md), [C09](09-characterize-settings-and-policy.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P20](34-approve-or-deny-a-particular-action.md); controlled endpoint.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-09, owner rulings under delegation: [ADR 0042](../../../docs/adr/0042-fetch-without-the-hosted-domain-check.md) (D40) fixes WebFetch. Ryuzi makes no domain-check request, fetches as `ryuzi/<version>`, and summarizes with the helper Model, else the active Model. The comparator's output with `skipWebFetchPreflight` is the comparison. Which Providers serve WebSearch is not decided.
- 2026-12-13, implementation checks on the P25 branch. The executable suite records the HTTP-to-TLS upgrade, headers, helper request, cache reuse, a denied rule, a same-origin redirect that ends at a different port, timeout, binary bytes saved under the Session and an oversized body. The changed port received no connection and the incomplete response sent no helper request. The fixture expectations informed these checks. A fresh paired comparator run and the other conditions in the [clearance](../clearances/P25.json) remain unverified.

- Review follow-up on 2026-12-13. The [executable checks](../../../tests/tool_loop.rs) exercise a qualified Anthropic helper selector, a compressed page with the advertised compress encoding, independent deadlines and idle limits, and transient binary results. The [recorded entry](../clearances/P25.json) covers the print contract of ADR 0042 only. The interactive path is present on this branch. Its approval, cancellation and transcript comparison remain pending separately. The cache is invalidated on a change of Session result folder.

- 2026-12-13, [paired WebFetch comparison](../waves/p25-webfetch-differential.md). Evidence `71bf1736-a17a-4074-ac77-9b84b8c84194` records 25 print case pairs. The unauthorized requests and redirect destinations were untouched, and expired deadlines sent no helper request. Evidence `33161f9c-dcd4-4b4a-8e6c-64827a7f2e42` records the six interactive approval and receipt cases for separate review.

### 2026-12-13 branch acceptance

The [WebSearch comparison](../evidence/P25-web-search.md) covers three print cases and four interactive decisions. The approved scope includes Anthropic WebSearch with explicit permission and interactive WebFetch without a hosted domain check. The owner accepted the scope recorded in [P25-interactive-webfetch](../clearances/P25-interactive-webfetch.json), [P25-web-search](../clearances/P25-web-search.json), [P25](../clearances/P25.json). This supersedes the earlier pending clearance for those entries. Integration into main remains pending.

The [branch review and verification](../waves/p15-p17-p25-p29-review.md) records both review axes and the final executable checks.

### 2026-12-13 independent review follow-up

The repeat checks cover invalid hosts, Unicode domain decisions, changed destinations and interactive approval. That comparison exercised the Provider-hosted search. ADR 0057 now sends explicitly permitted WebSearch to Exa for every Model. The Esc-only prompt and the same-origin redirect rule are recorded differences. See [ADR 0055](../../../docs/adr/0055-keep-inspection-read-only-and-grants-explicit.md), the [checks and limitations](../evidence/P25-review.md) and the [branch report](../waves/p15-p17-p25-p29-follow-up.md). Integration remains pending.

### 2026-12-13 recheck of 7e2ccc4

The owner chose matching in both Unicode and Punycode for deny, ask and allow rules. The [recheck](../waves/p15-p17-p25-p29-recheck.md) covers [WebFetch permissions](../evidence/P25-review.md) and the [paired search result checks](../evidence/P25-web-search.md), including multiple result sets.

### 2026-12-14 Tab to amend on the web prompts (P25-3)

Stock: the WebSearch prompt is the generic tool prompt, and its hint reads ` Esc to cancel · Tab to amend` on choices 1 and 3 and ` Esc to cancel` on choice 2 ([web-tools-120x40](../../../fixtures/authorization/web-tools-120x40.json), the WebSearch steps). Read from the reference's bundle, not measured: that prompt gives Yes and No a feedback input whose placeholders are `tell Claude what to do next` and `tell Claude what to do differently`, without the Bash prompt's `and` (`chunk-kjvk014p.js`, the `Tpe` component), and an allow's or a deny's words are passed on whatever the tool (`chunk-9mrg4cy5.js`, `acceptFeedback`). The WebFetch prompt has plain choices, no hint row and no input (the same fixture; `chunk-7efwbsvy.js`, `hasNoHintLine`), so it stays as it was.

Fix: the WebSearch prompt is amendable like the Bash prompt ([P20-amend](../clearances/P20-amend.json)), with the generic placeholders. Yes with words searches and sends the words as a text block after the search's result; No with words sends no search, refuses the call with the words and the Turn goes on. The words of a Yes are drawn as a prompt row under the search's rows. `tests/terminal_web_search.rs` and the shell's unit tests check the hint, the inputs and both requests.

Unverified: no stock screen of Tab on the WebSearch prompt was captured, so the placeholders, the cursor cell and the rows an amended search leaves in the transcript rest on the bundle and on the Bash measurement. The rows a refused-with-words search leaves are Ryuzi's own.
- 2026-12-14, WebFetch and WebSearch were unreachable in a real Session for the same reason: both schemas were deferred with nothing to load them, and every check here scripted a reply that called the tool. Both are offered directly until P53 ([ADR 0056](../../../docs/adr/0056-offer-deferred-tools-directly-until-tool-search-exists.md)). Their permission rules are unchanged. The owner also chose a search service for every Model, delivered under ADR 0057 of its own.
- 2026-12-14, WebSearch goes directly to Exa for every Model under ADR 0057. When a call needs approval, the shell names the service and offers to allow once, save a rule or refuse. Print requires a WebSearch grant. Either project settings file can turn search off. The user settings file can enable it. An optional key comes from the launch environment. The consent cases rest on `fixtures/authorization/web-tools-print.json` and `fixtures/authorization/web-tools-120x40.json`. The service request and correlated results have loopback checks. Still open are consent from checked-in local rules, subprocess key isolation, proxy handling for the loopback override, bounded HTTP framing and connection setup, finishing a streamed result before the service closes the response, and public-service and platform-specific checks.
- 2026-12-14, WebFetch and WebSearch are announced as deferred and offered after a ToolSearch hit under ADR 0058. Both tools still need their own grants. Lookup, later requests and switches follow `fixtures/context/tool-search-select-print.json`, `fixtures/context/tool-search-120x40.json` and `fixtures/context/tool-search-switches-print.json`. The definition stays out of requests while a deny covers the tool. A stored hit reopened under a deny stays unloaded when the deny is removed. Live service runs and the local WebFetch socket failures remain unverified.

- 2026-12-16, `ENABLE_TOOL_SEARCH=false`, `--disallowedTools ToolSearch` and a user deny rule on ToolSearch switch off tool search. In these requests and in requests to a Model without tool search, eligible WebFetch and WebSearch definitions are offered directly. With tool search on, they are announced as deferred and offered after a ToolSearch hit. A WebFetch call still needs its own grant. The switch and old-name measurements are `s6-false` and `s6-old-model` in `fixtures/context/tool-search-switches-print.json` (evidence `727c8742-0359-4eaa-b297-74e782f36636`).
