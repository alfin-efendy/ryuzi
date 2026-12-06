# Ryuzi: whole-product acceptance specification

**Scope:** F01–F15, with Windows Terminal as the first comparison platform. **Planning state:** acceptance seams and ticket breakdown approved; tickets published. D0 approved the design, not implementation or release. See the [delivery map](../../plans/README.md), [interaction contract](../../plans/interaction-contract.md), [inventory](../../plans/compatibility-register.md) and [published tickets](../../plans/ticket-breakdown.md).

## Problem and solution

A developer wants to use the same workspace assistant interactively, through a pipe, or from a connected client. A script depends on the bytes and status it observes; a person depends on focus, incremental output, visible effects and what survives a restart. A working chat loop alone does not meet either contract.

Ship one independently installed executable with a terminal interface and non-interactive adapters over the same application rules. Preserve observable public behavior under the conditions in which it is available. Own the identity, profile and assets. Multi-provider login adds access; it does not choose a destination for an existing conversation. A capability that needs a real peer, account or backend cannot be certified with a placeholder.

## User stories and acceptance

| ID | As a user… | Distinguishing observation |
| --- | --- | --- |
| F01 | As a script author, I can invoke a command, supply a prompt or stream, and handle success or failure without scraping a terminal. | Compare separate stdout/stderr bytes, status and EOF for valid input, a missing option value and interrupted output. Structured records contain no UI decoration. |
| F02 | As a terminal user, I can edit multiline input, see partial replies and leave the terminal usable. | At fixed sizes, inspect draft, focus, cursor, scrollback and shell state across paste, resize, cancel and exit in each advertised view. Check accessible output separately. |
| F03 | As a user, I can discover commands and workspace mentions that are actually available to me. | Filter a selector, dismiss it, and invoke the same choice by alias or with arguments. The draft survives cancellation; unavailable or stale choices cannot execute. |
| F04 | As a user with several Providers, I can authenticate, select a Model and decide who may receive prior turns. | The [three-prompt scenario](../multi-provider-chat/spec.md) goes to Anthropic, Anthropic, then OpenAI. Login, cancelled selection and confirmation alone send no history. Test the protected credential store separately. |
| F05 | As a user, I can see a Turn in progress and know whether it completed, failed or was interrupted. | Stop a stream between two chunks. Exactly one terminal outcome, no late output in the next Turn, no implicit reroute or duplicate chargeable retry. Expose unsupported options rather than claiming they took effect. |
| F06 | As a returning user, I can find, resume, fork or export the right Session, or opt out of persistence. | Restart after an interrupted append; show the valid prefix and recovery state, not a fabricated success. A fork keeps ancestry without changing its parent. Restoring history need not restore files. |
| F07 | As a developer, I can inspect and control the context of a request. | Compare the request received for two different workspaces: only eligible instructions, sources, attachments and memory are present. Compaction affects future context, not the source files or consent. |
| F08 | As the person responsible for a workspace, I can approve a particular Action, refuse it or interrupt it. | See the target before execution. Compare actual files/processes and the correlated result on approval, denial, changed arguments and cancellation. Text supplied by a tool cannot grant new authority. |
| F09 | As a user or administrator, I can tell which setting or policy applied and why. | Test conflicting sources in two workspaces, an invalid file and a restricted operation. A project preference cannot silently broaden authority. |
| F10 | As an extension user, I can discover, activate, reload and remove a contribution without sacrificing built-in commands. | Discovery alone runs nothing. A failing hook is contained; a disabled, stale or removed contribution cannot still execute. |
| F11 | As a client or peer author, I can negotiate capabilities, correlate requests and cancel work over the public protocol. | Compare records in each direction with a controlled peer, including malformed input and disconnect. No uncorrelated result or implicit grant. Internal events are not the public schema. |
| F12 | As a user, I can delegate within scope, leave acknowledged work running and return to it. | Detach, close the client, reach an approval, reattach after a cursor, then deny or stop. One writer, no duplicate Task, no unattended effect. Clean up only owned resources. |
| F13 | As a user with an optional host integration, I can choose the destination and tell whether the handoff happened. | Check a missing dependency, cancelled handoff and an authorized host receiving exactly the intended data. No silent clipboard, file or account transfer. |
| F14 | As a user of a connected service, I can distinguish supported, unauthorized, quota-limited and unavailable operations. | Observe an authorized equivalent handle a non-sensitive request and a denial. Offline handling, menu visibility and fixture responses are not evidence of a working hosted service. |
| F15 | As an operator, I can install, diagnose, update and remove the application without losing unrelated data. | Test clean install, a rejected update with the old version still runnable, a redacted support report, and explicit scope for data removal on a disposable profile. |

## Implementation decisions

- Follow the [domain glossary](../../GLOSSARY.md), [architecture](../../plans/001-product-design.md) and [accepted decisions](../../docs/adr/). Domain decisions do not depend on terminal widgets, provider protocols or storage. Add an adapter when the first behavior needs it.
- The input mode changes the presentation, not the permission to act. An Active Model, history consent and approval of an Action are distinct. Check the actual recipient at dispatch and the actual Action before its effect.
- Keep foreground cancellation, observer disconnection and stopping a Task distinct. Exclusive writer handoff and an Action started with no durable result (outcome unknown, no automatic replay) follow [ADR 0010](../../docs/adr/0010-credentials-rejected-prompts-headless-consent-and-journal.md).
- Resolve inventory entries in their real mode, platform and capability context. Record a deliberate difference with its rationale rather than changing a fixture to make an implementation pass.

## Testing decisions: acceptance seams

Start at the user-facing entry and observe the relevant effect. Use additional seams only when the outer surface cannot distinguish the wrong behavior. These are approved proof points, not a list of modules to scaffold.

| ID | Drive → observe | Catches | Does not prove |
| --- | --- | --- | --- |
| S1 | Executable with argv, pipes and a fresh profile → bytes, process status and profile effects | Parser/codec/management compatibility and absence of terminal output in a pipe | Interactive focus, live provider behavior |
| S2 | Keys, paste, resize and controlled stream ticks → terminal cells, cursor, scrollback and restored shell | Focus, partial rendering, accessibility and lifecycle | Actual recipient, disk durability; a test backend alone does not prove Windows Terminal behavior |
| S3 | Terminal or headless use case → recording Provider endpoints and an isolated credential store | Destination, exact Model ID, payload, non-dispatch and cancellation ordering | Real login, protection by the OS, billing or service availability |
| S4 | Public Session and Action operations in a temporary workspace and profile → effects, reopen/fork, process cleanup | Wrong root, stale writer, lost state, duplicate effect and permission scope | Cross-user protection or another platform's filesystem semantics |
| S5 | Versioned contribution, controlled peer or second client → public exchange and Task lifecycle | Activation, negotiation, scoped approval, late events, reattachment and cleanup | A real host, organization or hosted account accepts the integration |
| S6 | Isolated OS install/profile and an explicitly authorized external counterpart → actual stored, installed or received result | DPAPI, terminal/platform-specific behavior, packaging, real provider/host/service compatibility. Live provider proof uses OpenCode Free, each adapter through a free model of matching format; a subscription Provider is checked only until login succeeds and one prompt gets a reply ([ADR 0014](../../docs/adr/0014-providers-and-subscription-login.md)) | Other platforms, accounts or capabilities; a missing prerequisite is a blocker |

Repeat offline cases with controlled inputs. Keep raw captures, pins, keys and machine-specific paths external; retain only an opaque evidence ID, a project-owned expectation and its allowed normalizations. The S1 fixtures for [missing model value](../../fixtures/cli/missing-model-value.json), [root help](../../fixtures/cli/root-help.json) and [root version](../../fixtures/cli/root-version.json) characterize the comparator, not a Ryuzi binary. Verify only after comparing both sides under the same conditions.

## Open inputs and limits

- **M2 credentials and rejected first prompts: settled** by [ADR 0010](../../docs/adr/0010-credentials-rejected-prompts-headless-consent-and-journal.md). An environment credential takes precedence over the saved one, after the interactive approval prompt, and is never persisted. A first prompt rejected before transport stays in history as a failed Turn, with no request and no reroute. An unsubmitted prompt is never permission for a helper ([ADR 0007](../../docs/adr/0007-no-model-request-before-a-submitted-prompt.md)). No plaintext storage fallback.
- **Headless consent: settled** by ADR 0010. Headless modes cannot grant history consent: a run that would send existing history to a different Provider fails before dispatch, with exit 1 and a stderr message naming the destination. A consent channel in the control protocol is deferred to P19. A model selector is not consent.
- **Journal: settled** by ADR 0010. An atomically created lock file fences the exclusive writer, and each record carries a checksum. An Action without a recorded result is reported as "outcome unknown" and never replayed. A cursor older than retained output returns an explicit gap marker and the first available cursor. Missing output must not be presented as a complete replay.
- **Before claiming connected or platform coverage:** obtain the applicable authorized service, host or OS. Product-identity differences and explicit data import/export are in scope; sharing another application's private profile, credentials or assets is not. No unverified platform or conditional descriptor is a release claim.
