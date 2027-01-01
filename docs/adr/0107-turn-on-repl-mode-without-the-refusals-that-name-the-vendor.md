# 0107. Turn on REPL mode without the refusals that name the vendor

- Status: accepted
- Date: 2027-01-01
- Decided by: the owner for the rule and for the condition that a probe comes first; the sorting of the refusals is the agent's call
- Kind: deliberate difference for the refusals that are left out; parity for the rest
- Deviates from reference: yes: REPL mode is not refused because of the provider, the credentials, a compliance mark of the account, the vendor's remote switch or the Model
- Spec: f08-actions-and-tools/R53
- Amends: none
- Amended by: none
- Superseded by: none

## Context

With `CLAUDE_CODE_EXPERIMENTAL_CODE_MODE` set, the reference offers the REPL tool: the Model writes JavaScript that calls the other tools. Before it turns the mode on, the reference checks the run and refuses it for more than twenty reasons (`chunk-q8h9wc1w.js`). Some protect the user. Others are about the vendor's accounts, and no Provider but the vendor's can pass them.

The reference also asks the user once to accept two caveats before the mode comes on.

Ryuzi has had a JavaScript engine since ADR 0085 (QuickJS for highlight.js) and a bounded context for scripts since ADR 0088 (workflows).

## Decision

**Build it only when the mode can be seen.** f08-actions-and-tools/23 begins with a probe on 2.1.358. When the reference does not turn the mode on in the harness, nothing is built: the ticket reports the refusal, and R53 stays a row with that gap.

**The refusals Ryuzi keeps.** They stop the mode as in the reference, with the reference's reason:

| Group | Reasons of the reference |
|---|---|
| The user's or an administrator's settings | `own_settings`, `admin`, `admin_unread`, `turned_off`, `bad_value` |
| The set-up of the run | `no_setup`, `no_bash`, `tools`, `unprefixed_tools`, `next_launch` |
| A run that nobody watches, or that another program drives | `entrypoint`, `unattended`, `not_passed` |
| The engine's own check | `engine`, `runtime` |
| The user's answer to the caveats | `declined`, `unsaved` |

**The refusals Ryuzi leaves out**, because each names the vendor: `provider` and `provider_moved`, `credentials` and `credential_changed`, `compliance`, `gate` (a switch that the vendor sets from afar) and `model` (a list of the vendor's Models). Any Provider and any Model that takes tools can use the mode.

**The caveats stay.** The user accepts them once. Their text is Ryuzi's own and says what Ryuzi does, without the part about the reference's auto mode, which Ryuzi does not have in that form (ADR 0025).

**The engine.** The script runs in QuickJS in a context bounded as ADR 0088 bounds a workflow's script: a limit of memory, a limit of time, and no file, network or process access of its own. What it reaches, it reaches through the tools.

**Permissions.** The REPL call itself is not asked about. Each tool call inside the script is decided on its own, by the same rules, modes and hooks as a call that the Model makes directly.

## Options not chosen

- **Keep every refusal.** The mode would never come on for a Provider other than Anthropic, and for Anthropic only with the vendor's remote switch, which Ryuzi does not read.
- **Keep none.** The refusals of the first table protect a run that nobody watches, and an administrator who turned the mode off.
- **Defer it until after the first release.** The mode is an experiment of the reference, but it can be turned on locally, so decision D14 of the spec keeps it in.

## Consequences

- f08-actions-and-tools/23 has no open question left. It stays small when the probe refuses.
- The bounds of ADR 0088 were set for workflows. When a recording shows that a REPL script needs others, the ticket amends this record.
- A Model that is bad at writing such scripts can still be given the tool. The user turned the mode on, and the variable turns it off.

## Evidence

- `chunk-q8h9wc1w.js` in 2.1.337: the functions `I`, `Q`, `rAc`, `iAc` and `aAc` and the reasons they give, read on 2027-01-01.
- f08-actions-and-tools/23 for the tool's input and the two acceptances.
- The owner's answer, 2027-01-01.
