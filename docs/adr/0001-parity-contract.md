# 0001. Measure parity by observable behavior

- Status: accepted
- Date: 2026-12-06 (date of the first commit)
- Decided by: not recorded
- Kind: parity (agent's call)
- Deviates from reference: yes: multi-provider authentication and Model selection are the functional exception
- Spec: f15/R13; product-parity/D1; product-parity/D33
- Amends: none
- Amended by: 0026; 0036
- Superseded by: none

## Context

None recorded.

## Decision

Ryuzi matches observable behavior while keeping its own executable, branding, and global data directory. It reads project instructions only from `AGENTS.md` and does not depend on another application's installation, sessions, or credentials.

## Options not chosen

None recorded.

## Consequences

- Compare against the pinned external baseline in Windows Terminal. Given the same input, terminal size, and model responses, compare rendered terminal cells, keyboard interactions, screen transitions, command results, stdout, stderr, and exit codes. Use Ryuzi's own name and assets when checking branded regions. Untested behavior and platforms remain unverified.
- Accepted harness limitation (2026-12-07, under owner delegation): until the Windows Terminal certification (product-parity/D33) (M7), the inbox Windows console host (conhost) under [conpty-capture](../../tools/conpty-capture/README.md) is the comparison terminal for seam S2, because the harness cannot launch the console host bundled with Windows Terminal (access denied). A conhost comparison is not a Windows Terminal result; the Windows Terminal comparisons move to that certification.
- Multi-provider authentication is the functional exception. `/login [provider]` adds provider access without changing a usable active model. Only an empty session with no active model may adopt an available provider default. If there is no usable selection and no eligible default, direct the user to `/model`; login never chooses a destination for existing history.
- `/model` retains the reference interaction pattern. Model IDs come from provider catalogs or user configuration, not a built-in list. Display each ID unchanged and send the selected ID unchanged to its provider on the next request. In the CLI, use `--model <provider-id>::<model-id>` to disambiguate; only the first `::` separates the provider. An ambiguous bare ID fails without dispatch. Owner edit, 2026-12-08: [ADR 0036](0036-one-model-resolver-for-print-and-interactive-modes.md) (D33) gives print and interactive modes one resolver. A bare ID resolves to the active Provider first, then to the single connected Provider that serves it, and is ambiguous only among several connected Providers. After a login, a launch-configured Model without access stays if the new Provider serves it; otherwise, in an empty Session, the new Provider's Default Model replaces it, with a notice.
- In a session with history, selecting a different provider or selecting from no usable model requires informed consent. Name the destination and explain that the next explicitly submitted user prompt will include history. Cancellation keeps the current selection (possibly none). Confirmation changes routing only: no helper, fallback or delegated request can send session content to that destination before the prompt.
- Instruction files (2026-12-07, under owner delegation): `AGENTS.md` takes the place of the comparator's `CLAUDE.md` in every source it reads, with `~/.ryuzi/AGENTS.md`, `AGENTS.local.md`, `.ryuzi/AGENTS.md` and `.ryuzi/rules/` as the user, local, alternate and rules counterparts ([ADR 0026](0026-read-agents-md-where-the-comparator-reads-claude-md.md)). Ryuzi still reads no `CLAUDE` name.

**Amended 2026-12-23 — a sub-agent's Model family (orchestrator ruling; spec f12-background-and-delegated-work R12).** The `/model` bullet's rule that Model IDs come from Provider catalogs or user configuration, not a built-in list, has one exception. The Agent tool offers a sub-agent's Model by family (`sonnet`, `opus`, `haiku`, `fable`), and Ryuzi sent the family's name as a Model ID, which the Anthropic API refused with 404 (dogfood finding 2026-12-23 02:01). A family now names a Model of the Provider of the Turn's Model, a Combo's target in use, as the comparator chooses it: that Model when its ID holds the family's word (`awa` in `sHo`); else the comparator's ID of the family (`claude-sonnet-5-5`, `claude-opus-5-5`, `claude-haiku-5-5`, `claude-fable-5-2`) where the Provider lists it, as the Anthropic Provider lists every ID; else, on a Provider with a catalog, the newest Model it lists whose ID holds the word. With no such Model the family resolves as an ID ([ADR 0036](0036-one-model-resolver-for-print-and-interactive-modes.md)) and the call is refused as before. `--model` and `/model` still send an alias unchanged, and the comparator's `ANTHROPIC_DEFAULT_*_MODEL` variables, which remap its table, are not read (f04 R26).

**Amended 2026-12-24 — a family the Provider lacks keeps the Turn's Model (orchestrator ruling under the owner's delegation; spec f12-background-and-delegated-work R12).** The amendment above refused a family that the Provider of the Turn's Model lists no Model of. The owner's smoke test of 2026-12-23 ran a Session on a Provider without Claude Models, whose workflow agents asked for `opus`: as an ID the family went to the Anthropic Provider, which takes any ID, and every agent was refused for want of consent to send the conversation there. A family now never leaves the Provider of the Turn's Model: with no Model of it there, the sub-agent keeps the Turn's Model. This holds for each source of a sub-agent's Model (the Agent call's `model`, a workflow `agent()`'s `model`, an agent definition's `model`, `RYUZI_SUBAGENT_MODEL`), in print mode and in the shell. A Model ID, bare or qualified, resolves as before, and one of another Provider keeps the consent rule above. On a Provider that lists every ID, as the Anthropic Provider does, nothing changes.

**Amended 2026-12-24 — the family table also names the writer of a sub-agent's progress summaries (orchestrator ruling under the owner's delegation; spec f12-background-and-delegated-work R22).** The shell writes a background sub-agent's progress summary with the short request of notes that the recording and the comparator's source show: one message of notes after its own label system prompt, no tools, 2108 output tokens and low effort, at most every 30 seconds, while the conversation has three messages or more and has changed. Its writer is the `haiku` family, resolved as a sub-agent's family is by the amendment of 2026-12-23: a Model of the Provider that answers the sub-agent. Where that Provider lists none, the sub-agent's own Model writes it, as on the comparator's third-party path, and once that Model refuses the short request (400, 403 or 404) the summaries are print mode's one-Turn fork of the sub-agent's conversation, unless the refusal is of the account or of the conversation's length or content, which the fork would get too. They are that fork from the start where the comparator falls back to it, on the Anthropic Provider with `ANTHROPIC_SMALL_FAST_MODEL` or `ANTHROPIC_DEFAULT_HAIKU_MODEL` set, or with an `ANTHROPIC_BASE_URL` of the user's own and a key that is not an Anthropic API key (`sk-ant-api…`): such a gateway may not serve the `haiku` family. Print mode's summaries stay off without `RYUZI_AGENT_PROGRESS_SUMMARIES`.

[ADR 0042](0042-fetch-without-the-hosted-domain-check.md) and [ADR 0007](0007-no-model-request-before-a-submitted-prompt.md) still hold. No built-in Model list is added: the writer's ID is the existing family table's, or one that the Provider's catalog lists, or the sub-agent's own. The summary request follows a submitted prompt that started the sub-agent, and goes only to the Provider and account that answer it. WebFetch's summary and the session title keep the helper Model.

## Evidence

None recorded for the decision. The summary writer's amendment: fixture `background/subagent-view-activity-120x40.json` (its requests at 35 s and 65 s, and the footer row's summary), the comparator's code `chunk-4zpg8dzx.js` (`jd`, `f3o`) and `chunk-48dbct1s.js` (`fgn`, `ugn`) and the tests that f12-background-and-delegated-work R22's ledger row names. The family amendment of 2026-12-24: the tests that R12's ledger row names (`a_family_the_sessions_provider_lacks_keeps_the_sessions_model`, `a_qualified_model_of_another_provider_still_needs_consent`). The amendment of 2026-12-23: fixture `background/subagent-model-print.json` (summary; cases x-c-haiku, x-c-fable, x-bg-c), the comparator's code `chunk-apeq4vjx.js` (`sHo`, `awa`) and `chunk-gx03qqms.js` (`provider_alias_targets`), and the tests that f12-background-and-delegated-work R12's ledger row names.
