# Review of P15, P17, P25 and P29

This is the historical review through `557c85f`. The [follow-up](p15-p17-p25-p29-follow-up.md) supersedes its verification claims.

This review covers the work after `c205170` on `rewrite/p15-p17-p25-p29`. The two reviewers examined the changes independently and rechecked their findings after fixes. The scoped clearance records describe the owner's accepted behavior. Integration into main is pending.

## Standards

The review raised four possible breaches of the documented standards and two maintainability concerns.

| Finding | Resolution |
| --- | --- |
| A prior account's opaque credential could survive export after a switch or logout. | The Session mask recognizes previously connected accounts. The restart check then reproduced the case of an unavailable old key. Under [ADR 0054](../../../docs/adr/0054-mask-known-credentials-in-new-session-records.md), the recorder masks recognized credentials in new text before append. The export and the resumed request both use the saved replacement. |
| The shell was the only guard against compacting an empty Session. | The Chat use case now returns no outgoing request for empty history. |
| An idle wake appeared to bypass write stabilization. | The [watcher measurements](../evidence/P29.md) distinguish a full catalog refresh on wake from a normal file change. The former is debounced for 300 ms and the latter still waits one second for stable writes. |
| WebSearch approval omitted the domain filter. | The approval shows any supplied allowed or blocked domains before the user can grant permission. |
| Repeated switches classified the two network tools independently. | A shared predicate now classifies the tools for presentation, cancellation and schema deferral. |
| Raw JSON values and string fields represented a search filter. | A typed choice keeps allow and block filters mutually exclusive after validation. |

## Spec

| Finding | Resolution |
| --- | --- |
| P15 required a readable export without credentials, including after a provider switch. | File, clipboard and suggested names share the same mask. The restart regression reads the saved file after the original key is removed. |
| The interactive source-less fork with an explicit ID lacked a paired comparison. | [P15](../issues/29-fork-clear-or-export-the-intended-history.md) records the additional run. Both products created a fresh journal with the chosen ID and no inherited history. |
| P17 lost the empty compaction notice on restart. | The error is a local command record. The [context checks](../evidence/P17.md) also confirm the receiver sees separate user and assistant roles when counting an exchange. |
| P25 could prompt and save a grant for an unsupported Provider. | The actual responder is checked before any permission dialog. See the [search evidence](../evidence/P25-web-search.md) and [WebFetch evidence](p25-webfetch-differential.md). |
| P29 could run a same-named replacement after Tab completion. | The draft retains the selected contribution through edits and history navigation. A stale selection is refused. A new selection may run the replacement. |

The Standards review closed six findings, including two maintainability concerns. The Spec review closed five. The highest-impact issue on each axis was disclosure of a prior credential in an export. Pre-existing journal entries, the native clipboard, Windows Terminal and public search services remain outside the verified scope.

## Verification


The following checks ran on the code in `286008d8400c2e1462a3d43ef7b3d7a9e2b7dc12` on 2026-12-13.

| Check | Result |
| --- | --- |
| `cargo test --locked -j 3 --no-fail-fast` | 892 passed, 0 failed. Cargo skipped 133 by default. |
| Explicit conhost lane | 22 of the 133 skipped tests ran and passed. These covered 6 context tests, 6 Session tests, 7 discovery and reload tests, 1 plugin test, 1 WebSearch test and 1 contributed-command test at two terminal sizes. The other 111 are outside this verification. |
| Tool packages | 21 mock-provider tests and 2 conpty-capture tests passed. |
| Formatting, Clippy and Git | `cargo fmt --all -- --check`, formatting checks for both tool packages, `cargo clippy --locked --all-targets -- -D warnings` and `git diff --check main..HEAD` passed. |

The controlled endpoints and conhost probes exercise the scoped entries. See the individual comparison reports for unmeasured cases, product-identity differences and limitations.
