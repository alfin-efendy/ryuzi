# P25 WebSearch comparison

On 2026-12-13, evidence `331c0921-06b8-4929-af29-440916412cae` paired Claude Code 2.1.337 with Ryuzi on Windows. Each case used a new profile, trusted workspace, dummy API key, loopback Messages endpoint and a refused external proxy. Interactive runs used conhost at 120 by 40 with `--permission-mode default`. Earlier print checks used `4758462f-1e32-4dfa-9946-d5274af8a859`. The independent reference rerun with explicit default mode used `0d05a086-128e-455b-bdb5-beab65b6dc41`. Automatic permission mode on the reference produced a separate hosted-check notice and was excluded.

Submit a short prompt and return one WebSearch call for the synthetic query `garden birds` on the first request to the selected Model. The receiver answers subsequent requests with plain text. Compare calls to this Model, the follow-up result, and workspace local settings. Background title requests on the reference are separate under ADR 0007.

| Action | Both executables |
| --- | --- |
| Print without a grant | Two calls. A correlated permission error goes back to the Model. |
| Print with both allow and deny | Two calls. The disabled tool cannot dispatch a search. |
| Print with an explicit allow | Three calls. The middle request has the same Model, one user message, one web_search_20250305 server tool with max_uses 8 and automatic tool choice. |
| Enter on Yes | Three calls. The query and the zero-search receipt remain visible. No settings change. |
| Down and Enter | Same requests. Only this choice adds WebSearch to permissions.allow in the workspace's local settings. |
| No or Esc | One call. No search, follow-up or saved rule. |

The [shell regressions](../../../src/adapters/input/tui/tests.rs) also show the filter before approval and verify that an unsupported responder cannot request a persistent grant. The permitted print requests agree on the search message, tool, choice and returned result including the original tool use ID. The system instructions are Ryuzi's own. The [print checks](../../../tests/tool_loop.rs) also exercise the two domain filters, baseline permission modes, settings precedence, source links, encrypted content exclusion and server errors. [Interactive checks](../../../tests/terminal_web_search.rs) cover the choices and [routing checks](../../../src/application/chat/tests.rs) cover unsupported Providers. These extra cases test [ADR 0053](../../../docs/adr/0053-require-explicit-permission-for-anthropic-web-search.md) locally. A live search service, subscription access, Windows Terminal and every layout of the prompt remain unverified.

Post-review evidence `8ce45672-acd3-4d96-aeff-99f2c9b82989` reran all seven Ryuzi cases. The three print cases recorded three, two and two selected-Model calls in allow, missing permission and deny order. Yes and the saved choice each recorded three calls. No and Esc each recorded one. Only the saved choice persisted an allow rule.

## Nonzero results on the recheck of 7e2ccc4

Evidence `eb9c4b0d-8560-4b7f-9846-222e25e36195` repeated an explicit Yes on conhost with one and two synthetic server searches. The two clients displayed the same `Did 1 search` and `Did 2 searches` rows. The follow-up to the selected Model differed. Ryuzi moved public links to the end and combined separate result sets. Claude Code 2.1.337 kept one group for each result in its original position.

After the fix, `eb9c4b0d-8560-4b7f-9846-222e25e36195-fixed` repeated those Ryuzi launches. Evidence `aa0ae074-6b72-4a75-a5cd-674a6b8b5133` also paired three print cases with an explicit grant. The responses contained interleaved text and two result sets, one empty result set followed by text, or two result sets without prose. An empty set gives `No links found.` and consecutive text blocks stay together. All five pairs issued three requests each to the selected Model. The complete correlated tool result matched for each pair, including link order, public fields and whitespace. Both conhost result rows matched. The synthetic encrypted field was absent.

The [print check](../../../tests/tool_loop.rs) now expects the measured order. The [adapter check](../../../src/adapters/output/anthropic.rs) exercises both streaming and single-message responses, including adjacent text and an empty result set. These probes reused the controlled setup above and made no public search.
