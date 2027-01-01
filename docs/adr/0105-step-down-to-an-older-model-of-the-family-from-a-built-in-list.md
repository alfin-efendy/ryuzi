# 0105. Step down to an older Model of the family from a built-in list

- Status: accepted
- Date: 2027-01-01
- Decided by: the owner for the built-in list; where it applies is the agent's call
- Kind: parity with the reference at 2.1.358, and a second exception to the rule that Ryuzi has no built-in list of Models
- Deviates from reference: no
- Spec: f04-provider-access-and-models/R29; f12-background-and-delegated-work/R12
- Amends: 0001; 0099
- Amended by: none
- Superseded by: none

## Context

When an account cannot use the newest Model of a family, the reference goes on with an older one. In 2.1.337 it did so on Amazon Bedrock and Google Vertex AI only. Since then it also steps down where a gateway at `ANTHROPIC_BASE_URL` refuses the newest Opus or Sonnet, and where an agent names a family on the vendor's own API (changelog 2.1.352, 2.1.354). The older Models come from a table in the reference.

ADR 0001 says that Model IDs come from a Provider's catalog or the user's configuration. ADR 0099 keeps one exception: `FAMILIES` names the newest Model of each family for a sub-agent. A list of older Models needs the same exception. Without one, a family has nowhere to step down to on a gateway that lists no Models, and that is the case the reference repaired.

## Decision

**The list.** Beside its newest Model each family has an ordered list of older ones, newest first, for the Claude Models that Anthropic still serves. It stands with the table of ADR 0099, in `crates/ryuzi-engine/src/domain/model.rs`. f04-provider-access-and-models/19 fills it from its recording of 2.1.358. An ID that no recording shows comes from Anthropic's public documentation, and the ticket names the page.

**When a run steps down.** All of these hold:

- The Model was named by its family, not by an ID: a sub-agent's or a workflow agent's family, the family of the definition that `--agent` runs, or `--model` and `/model` with an alias.
- The Turn's Provider speaks Anthropic's Messages protocol and refuses the Model because the account or the gateway does not have it: 404 `not_found_error` or 403 `permission_error`, as the recording shows them.
- Nothing of a reply has arrived.

The next request then names the next Model of the list, on the same Provider and the same account. Where the Provider has a catalog, a Model that it does not list is passed over. The refusal is remembered as long as the reference remembers it, unless `RYUZI_SKIP_MODEL_ACCESS_MEMORY` is set. `RYUZI_NO_MODEL_FALLBACK` and `RYUZI_DISABLE_MODEL_ACCESS_FALLBACK` each turn the stepping down off.

**What does not change.**

- An ID that the user named is never replaced by a step of the list. The refusal is shown, as today.
- `--model` and `/model` still send an alias unchanged first (ADR 0001). When it is refused, the first step is the newest Model of the family.
- `--fallback-model` is a list of the user's own (ADR 0034). It is used first, and the built-in list only after it.
- No step leaves the Provider (ADR 0001, ADR 0075).
- A Model that is blocked by the user's or an administrator's settings is passed over as if it were not in the list.

**What is told.** The shell shows the reference's row when a request goes to another Model than the one that was named. Print mode tells the Model that answered in its result, as it does for a fallback Model.

**The retired IDs.** The reference moves a request for Opus 4 or Opus 4.1 to the current Opus and says so, unless `CLAUDE_CODE_DISABLE_LEGACY_MODEL_REMAP` is set. Ryuzi does the same with `RYUZI_DISABLE_LEGACY_MODEL_REMAP`. This is the one case in which an ID that the user named is replaced, because the vendor no longer serves it.

## Options not chosen

- **Only Models that the user pinned or the Provider lists.** A gateway without a listing, which is where users met the fault, would still fail on every message.
- **No stepping down at all.** It would leave requirement R29 out, and a sub-agent's family would fail on an account without the newest Model.

## Consequences

- A new Claude Model means a change of two values: the newest Model of its family and the list below it.
- The list holds Claude Models only. A family's word means nothing at OpenAI, Antigravity or OpenCode.
- The ladders of the cloud platforms wait with the platforms, which are deferred until after the first release. f04-provider-access-and-models/19 no longer waits for them.
- The spec's anti-goal "a Model ID that Ryuzi invents" stands. Every ID of the list is the vendor's.

## Evidence

- The ladders and the variables in 2.1.337: `chunk-48dbct1s.js`, `chunk-z79m1y9t.js`, `chunk-w25k57xn.js`, as f04-provider-access-and-models/19 describes them.
- The changelog entries of 2.1.352 and 2.1.354.
- The strings of 2.1.358 hold the refusal's sentence, the row of a remapped Model and the name of its variable, read on 2027-01-01.
- The owner's answer, 2027-01-01.
