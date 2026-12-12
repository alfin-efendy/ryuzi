# Provider review

The two independent reviews covered the changes from `83ec7f1` through `0024872`. The table entries describe the findings at the reviewed commit. The final column records the follow-up on this branch.

## Standards

| Severity | Finding and rule | Follow-up |
| --- | --- | --- |
| High | `src/application/chat.rs:704` cleared the Combo before consent. Cancelling lost the routing choice, contrary to ADR 0001. | Clear it after selection or confirmation. Leaving a Combo with history requires consent even for the same Provider. |
| High | `src/main.rs:294` could disconnect an unrelated saved Provider on bare logout with a public Model or Combo configured. ADRs 0035 and 0036 require the active destination. | Refuse bare logout for these selections and ask for the account. |
| High | `src/application/chat.rs:585` dropped the active Combo after an unrelated logout. ADR 0035 preserves independent access. | Invalidate only a plan containing the removed account. |
| Medium | `src/adapters/output/openai.rs:223` duplicated connection-failure classification in three adapters, a possible Duplicated Code smell. | Centralize transport classification in `http.rs` and retain the retry tests. |

## Spec

| Severity | Finding and requirement | Follow-up |
| --- | --- | --- |
| Critical | `src/adapters/input/print.rs:372` could resume work history on a different account without consent. R9 requires refusal before headless transfer. | Bind print records to the Provider, endpoint and credential revision. Refuse resumes when identity is missing or different. The sessions tests cover changed accounts, replacement, endpoint changes and rename. |
| High | `src/adapters/output/openai.rs:807` treated missing usage as zero, which could allow further paid requests under R5. | Track absent input and output counts across the three protocols. Stop budgeted paid work on incomplete usage. |
| High | `src/adapters/output/quota.rs:108` dropped confirmed exhaustion after five minutes despite a future reset. R12 requires the account to stay ineligible. | Keep an exhausted window until reset or a replacement reading. The two-account test ages the snapshot before dispatch. |
| Medium | `src/adapters/output/anthropic.rs:209` reused the primary token ceiling and betas on fallback. R5 and ADR 0034 require Model-specific requests. | Read per-Model output limits, effort and beta settings. The loopback test inspects the fourth request after three overload responses. |

Standards had four findings with High as the highest severity. Spec had four findings with Critical as the highest severity. The [verification notes](verification.md) distinguish those corrections from the unresolved native grants, subscription limits and credit redemption in R6, R7 and R10.
