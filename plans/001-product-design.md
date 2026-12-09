# Ryuzi product and architecture design

**Status: D0 approved for characterization.** Ryuzi is a native Rust coding assistant with a Ratatui terminal interface and a scriptable CLI. A developer should be able to start in a workspace, provide context, receive a streamed answer, review proposed actions, inspect their results, and continue that work later. A script should be able to use the same engine without opening a terminal UI.

The target is observable parity, not just a working chat loop. The [compatibility register](compatibility-register.md) covers the product surfaces; the [interaction contract](interaction-contract.md) describes how people and scripts move between them. The [delivery map](README.md) orders the work. The [multi-provider scenario](../.scratch/multi-provider-chat/spec.md) specifies one part of this design, not the entire product.

## Contract and limits

| Decision | Consequence |
| --- | --- |
| Match behavior visible to users and scripts. | Compare commands, key sequences, terminal cells, state changes, side effects, output streams and exit status. Internal storage and rendering technology need not mirror the comparison implementation. |
| Own the application identity. | Ship one `ryuzi` executable, original UI assets, an independent profile and project-owned fixtures. `AGENTS.md` is the only project instruction filename. Never depend on another installation or read its profile implicitly. |
| Multi-provider access is the functional exception. | `/login [provider]` connects a Provider. `/model` selects a provider-qualified Model. Connecting a Provider is not consent to send it a conversation. |
| Windows Terminal is the first baseline. | Linux and macOS require their own terminal, shell, credential and process-lifecycle checks. A cross-platform build is not a parity result. Until P50, S2 comparisons run on the inbox conhost, an accepted harness limitation ([ADR 0001](../docs/adr/0001-parity-contract.md)). |
| External capabilities must be real. | An installed extension, available model, authorized account, and reachable backend are different conditions. Never display a simulated success or borrow another application's identity to satisfy a contract. |

The [accepted decisions](../docs/adr/) take precedence over proposals here. Exact keybindings, public schemas, settings precedence, gated command visibility and exit codes must be characterized where not yet measured. This document specifies where those facts belong and how to test them; it does not turn an unmeasured behavior into an implementation fact.

## Architecture: one executable, dependencies pointing inward

DDD organizes rules by what can change together. Layers govern dependency direction. Ports and adapters isolate terminal, operating-system, persistence and provider I/O. Start with one Cargo package and one executable. Foreground work can run in the UI process; an explicitly detached Session needs an owner that can outlive that process.

```text
             CLI / print / programmatic input      Ratatui input + view
                            \                         /
                             application use cases
                          commands -> domain -> events
                                 |         |
                     application-owned     pure decisions:
                         I/O ports         Session, routing, policy
                             ^
             provider, store, workspace, tool, extension and OS adapters

main.rs chooses adapters, connects ports, and owns process shutdown.
```

Proposed implementation layout (create each module when its first behavior lands):

| Location | Responsibility | Must not own |
| --- | --- | --- |
| `src/domain/` | Session transitions, model identity, turn state, history-sharing decisions, workspace/action policy | Terminal keys, HTTP, filesystem paths used for storage, vendor response types |
| `src/application/` | Open/resume a Session; connect a Provider; select a Model; submit/interrupt a turn; authorize actions; manage tasks. Own effect ordering and port interfaces. | Drawing a screen, reading process-global credentials, constructing platform adapters |
| `src/adapters/input/` | CLI parser and output codecs, Ratatui input/focus/render loop, programmatic protocol decoding | Selecting a fallback Provider, permission policy, editing persisted history directly |
| `src/adapters/output/` | Provider protocols, protected credentials, session journal, filesystem/process operations, extension transports, platform integrations | Changing the Active Model or widening authorized scope |
| `src/main.rs` | Load a profile, assemble live adapters, select interactive or non-interactive mode, shut down cleanly | Domain decisions or test providers advertised to users |

A keypress, a structured input record and a slash command can request the same use case. They need not have identical presentation. A ratatui widget must not have its own implementation of login, tool approval or history transfer.

## Domain ownership and invariants

Use the [project glossary](../GLOSSARY.md) for established terms. Additional module names below are design proposals, not new bounded contexts.

| Owner | Data and decisions |
| --- | --- |
| Workspace | Working root, allowed extra roots, effective instructions, settings origins and trust state. Discovering a file is not permission to execute it. |
| Session | Stable identity, workspace reference, ordered Conversation History, optional Active Model and history-transfer state. Forking creates an independent continuation; resuming restores the chosen Session, not merely the last screen. |
| Model access | A Model is addressed by `(Provider ID, Model ID)`. Preserve the provider-supplied or user-configured ID unchanged. A credential, a catalog entry, a Default Model and an Active Model are not interchangeable. |
| Turn | One submitted prompt and its ordered answer/tool activity. Pin its destination when submitted. Treat deltas as parts of a reply, not separate chat turns. Completion, interruption and failure are distinct outcomes. |
| Action and permission | A tool request records its origin, target, arguments and scope. An approval applies to the action presented. Changing the target or arguments requires another decision. |
| Task | An identifiable foreground, background or delegated activity, its owning Session, limited capabilities, status, output cursor and cancellation handle. Task output is not automatically Conversation History. |
| Extension catalog | Descriptions, origin, availability and capabilities of commands, skills, hooks, tools and integrations. Registration is separate from activation and execution. |

### Routing, access and consent

API-key login for Anthropic and OpenAI is the first live integration. Offer account flows (including challenge, cancellation and refresh) only through authorized, functioning integrations. Subscription login and OpenCode Free follow [ADR 0014](../docs/adr/0014-providers-and-subscription-login.md). Live proof runs against a local Ollama server, and Ryuzi never imitates another client ([ADR 0017](../docs/adr/0017-live-proof-against-a-local-ollama-server.md)). Login and catalog discovery carry no Session content. Model IDs come from the catalog or user configuration, not the binary.

| State or event | Selection and allowed effect |
| --- | --- |
| Login with a usable Active Model | Preserve it, even if the new Provider has a Default Model. |
| Login without an Active Model, empty Conversation History | Select the new Provider's available Default Model; otherwise leave the selection unset and offer `/model`. |
| Login while a launch-configured Model has no access, empty Conversation History | Keep it if the Provider just logged in to serves it; otherwise select that Provider's Default Model with one notice naming both Models, or, without a Default Model, leave the selection and offer `/model` ([ADR 0036](../docs/adr/0036-one-model-resolver-for-print-and-interactive-modes.md)). |
| Effective access is lost on logout or revocation, or the selected Model is confirmed unavailable on resume | Unset the unusable Active Model and discard any pending selection. Keep the history. A catalog timeout is not proof of removal or permission to substitute another Model. |
| Login without a usable Active Model, nonempty Conversation History | Add access only. Leave the Active Model unset until an explicit selection and consent; a Default Model cannot acquire the history. |
| Explicit selection with history: no usable Active Model, or the target belongs to a different Provider | Name the target and explain when it will receive history. Until confirmation, keep the previous selection (possibly none). Cancel leaves it unchanged. Accept sets the Active Model to the target, **awaiting a prompt**; it sends nothing. |
| Explicit selection in an empty Session, or between Models of the same active Provider | No new transfer confirmation. A same-Provider model change must not clear an existing wait for the first prompt. |

**CLI resolution.** One resolver serves print, interactive and protocol callers ([ADR 0036](../docs/adr/0036-one-model-resolver-for-print-and-interactive-modes.md)). A bare `--model` ID resolves to the active Provider if it serves the ID, else it must match exactly one connected `(Provider ID, Model ID)` pair. Zero matches is unknown, or, when only Providers without access list the ID, an error that names them and says how to connect; several connected matches outside the active Provider are ambiguous, even with a Provider default. List the candidate Providers on ambiguity; leave selection unchanged and send no inference request. The qualified form is `--model <provider-id>::<model-id>`: split at the first `::` and preserve the remaining ID verbatim, including `/` or further `::`. Use the qualified form for a literal ID containing `::`. Resolving a selector is not consent; interactive, print and protocol callers use the same selection rules.

**History dispatch rule.** Immediately before *every* provider request carrying Session content, require a usable Active Model and an actual recipient matching its authorized Provider. Otherwise send nothing. This includes summaries, attachments and tool results derived from the conversation; a pending destination is not an authorized route. Apply the same check to compaction, prompt suggestions, fallback, tool continuations and delegated requests. A different Provider requires the normal selection and consent flow; otherwise reject without sending. A queued request pinned to an obsolete route cannot be sent or silently rerouted.

After a protected selection, only dispatch of a **new, explicitly submitted user prompt** to that Provider releases the first-transfer restriction. An explicit user prompt from a supported print/protocol client counts; `/compact` is a control command and does not. Local-only work may proceed. Until that dispatch, deny or defer remote helpers, including autocompaction: if the prompt cannot be sent without remote preprocessing, return a recoverable error and keep waiting. After dispatch, helpers still require the authorized destination and their own applicable policy. Credentials, control inputs and provider-private metadata stay out of conversation payloads.

On resume or fork, revalidate the destination and preserve any outstanding first-prompt restriction. If routing state for inherited history cannot be established, leave the Active Model unset and require selection and consent. A subtask inheriting content cannot evade this check by starting an empty child Session.

Keep secrets provider-scoped. On Windows, persisted credentials use current-user DPAPI; failure is an error, never a plaintext fallback. Environment credentials stay transient. Distinguish local disconnection from provider-side revocation. When both sources exist, the environment credential takes precedence after the interactive approval prompt and is never persisted ([ADR 0010](../docs/adr/0010-credentials-rejected-prompts-headless-consent-and-journal.md)).

## Ports that earn their place

| Application interface | Contract at the seam | Adapters and proof |
| --- | --- | --- |
| Provider access and catalog | Discover available Models or an explicit user configuration; report method availability and failure. Login/catalog inputs contain no Session history. | Real provider-specific access protocols vs controlled catalogs with missing defaults, duplicate IDs or expired access |
| `CredentialStore` | Load, save or remove a credential scoped to a Provider and method. A failed save must not report successful persistence. | Protected Windows store vs in-memory test store; separate OS-level save/reload/failure check |
| Inference | Dispatch a context snapshot with cancellation only after the application checks recipient and first-transfer state. Emit ordered text, tool requests, usage and a terminal outcome, or report unsupported capability. | Recording adapters distinguish the first submitted prompt from an auxiliary request to the same or a different Provider. |
| Session storage | Create, load, list, and fork. Only the current owner can append, at an expected revision. Reject stale writers after handoff. | Versioned local storage vs a temporary store; reopen after interruption and compare history |
| Workspace and tools | Resolve context inside permitted scope; describe intended effects before execution; return typed results, diffs or errors. Recheck effective policy at execution time. | Local filesystem/process adapters vs an isolated test workspace that records or denies effects |
| Extensions and external tools | Discover manifests, negotiate supported capabilities, invoke approved actions, cancel and disconnect. Keep peer errors local to that integration. | Local lifecycle hooks, skill/plugin loaders and MCP clients/servers vs a controlled peer |
| Task supervision | Start within granted scope, observe ordered output, attach/detach, stop and clean up. Distinguish a lost observer from a finished task. | Local process supervisor; authorized remote adapter where available; test supervisor with a controllable clock |

### One turn through the layers

The input adapter submits a command with the Session identity. The use case validates its state, resolves the Active Model, assembles context and starts the first provider request for the turn. Deltas update a presentation projection. A tool request pauses execution of that action: the policy decision precedes any side effect. On approval, the tool adapter returns a correlated result; on denial, no tool runs. Eligible results can start another request to the same destination within that turn. Terminal outcomes finalize the history record once and release resources. Both print and interactive adapters observe the resulting events; neither interprets raw provider events independently.

Use session, turn and action IDs to correlate late events. Drop data for an obsolete stream rather than attaching it to the current turn. Do not replay a file write or process action after a crash merely because its reply was not journaled.

Proposed internal event vocabulary, independent of public wire shapes:

| Event or record | Identity and payload | Lifetime |
| --- | --- | --- |
| `TurnStarted` | Session revision, turn ID, provider-qualified Model, submitted content blocks | Journal once if persistence is enabled |
| `ReplyDelta` | Turn, request and block IDs, ordered incremental content | Live rendering/stream output; fold into committed reply blocks |
| `ActionProposed` / `ActionResolved` | Turn/action IDs, operation and scoped target, outcome and authorized result | Keep enough information for history and recovery without persisting grants as reusable authority |
| `TurnEnded` | Turn ID, completed/interrupted/failed outcome, committed blocks and available usage | Finalize once; an interrupted or incomplete reply is not a successful completion |
| `SelectionPending` / `SelectionCommitted` | Optional source, target Model and Session revision | A pending confirmation is transient and invalid if the revision or destination changes. A confirmed transfer records the wait for an explicit prompt, not a chat turn. |

Normalize provider responses to typed content blocks. A tool reference, attachment, public reply and provider-private metadata are not interchangeable text. If a target cannot accept a required block, report the limitation before sending rather than silently losing context or forwarding private data.

## Data, recovery and trust

| Data class | Proposed storage and lifecycle |
| --- | --- |
| Settings and trust | Separate user profile, project settings and managed policy. Retain the origin of each effective setting for diagnostics. Resolve display preferences separately from security policy: a workspace preference cannot grant itself broader access. Measure public merge order and invalid-setting messages before freezing them. |
| Session records | Versioned, append-oriented records plus a rebuildable list/search index. Persist stable identities, ordered committed blocks and terminal turn states. Use revision checks and atomic metadata replacement. A damaged tail must not destroy the valid prefix; report recovery, not false success. Honor non-persistent sessions. This is a proposed private format, not an interchange standard. |
| Context and checkpoints | Build a request snapshot from selected instructions, permitted files/attachments, tool results and Conversation History. Compaction changes future context, not the source workspace. Track workspace checkpoints separately: restoring a conversation, restoring files and restoring both are different user effects. Preview affected scope before changes. |
| Credentials | Protected provider-specific storage outside the workspace and Session journal. Resolve secrets at the adapter that needs them. Redact them from diagnostics, captures and exports. |
| Tasks, extensions and diagnostics | Persist only what is needed to list, resume or diagnose. Revalidate trust on reattachment or changed extension content. Use bounded output buffers; opt-in diagnostics distinguish transport failures, policy denials and cancellations without logging prompts or keys by default. |

Treat project files, remote content, model output and extension messages as data. They cannot grant permission. Local tools, hooks, background work and connected integrations use the same authorization path. File changes show the intended target and diff when applicable; a denied action leaves the workspace unchanged. On client shutdown, drain or cancel foreground-only work, disconnect observers and restore terminal state. This is not a stop request for explicitly detached work. Local help, basic navigation and offline tests have no hidden network dependency.

### Detached work: owner and observers

One owner at a time writes a Session journal. The foreground process can own it initially. A detach is successful only after a longer-lived supervisor takes exclusive ownership and acknowledges the handoff; the old owner can no longer append. An unconfirmed handoff is not reported as detached. The ownership token, locking and recovery follow [ADR 0010](../docs/adr/0010-credentials-rejected-prompts-headless-consent-and-journal.md); the supervisor can be another process of the same executable.

Attaching clients observe or submit commands *through* the owner. They resume after their last observed output sequence, without starting a new task or duplicating output. A disconnect removes the observer, not the owner. An explicit stop reaches the owner, which cancels work and cleans up its resources.

If a detached action requires a new human decision, pause without executing it. An authorized observer can review the same pending action after reattachment; stop, expiry or a changed action cancels the pending approval without applying the effect. No observer means no implicit approval. A non-interactive foreground run with no supported decision channel fails rather than waiting indefinitely.

## Extension, host and distribution lifecycle

- **Discover → validate → activate.** Reading a manifest lists names, origin, required capabilities and version compatibility without running extension code. Resolve naming conflicts visibly. Activation checks trust and effective policy; one failing extension must not prevent an unrelated built-in command from working.
- **Handle → reload → remove.** Hook output is typed input to the relevant lifecycle stage, not an implicit permission. Bound each invocation and report timeouts. Reload publishes a new registry revision; stale callbacks cannot execute a newly redefined command. Disable/remove unregisters commands and cleans up owned resources.
- **Connect → negotiate → close.** MCP peers and programmatic clients negotiate public contracts independently of the core event model. Correlate cancellation and replies with request IDs, isolate peer credentials, and show when an integration is unavailable. A remote or delegated request cannot acquire more authority than its owning context.
- **Install → verify → update or roll back.** Package the native executable for each supported platform. Use a Ryuzi-owned distribution channel and validate artifacts before replacing an installation. A failed update must leave a runnable version. Keep binary removal separate from explicit deletion of project or Session data; test cleanup on disposable profiles.

## Compatibility and release gates

See the [register](compatibility-register.md) for all feature families and the [interaction contract](interaction-contract.md) for user journeys. For each public entry, create a local tracker ticket with its family, prerequisites, alias/arguments, focus or I/O mode, expected result, side effects, failure/cancel case and evidence status. Static presence is not evidence of visibility, and a passing fixture is not evidence of a working live integration.

Once implementation exists, CI should run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test --locked` (also `--offline` with cached dependencies), in the root crate and in each dev-only package under `tools/` ([ADR 0011](../docs/adr/0011-tools-clearances-records-and-raw-captures.md)). Keep deterministic provider, workspace and terminal tests independent of accounts. Add separate Windows pseudo-terminal and authorized live lanes. Compare stdout, stderr, exit codes, filesystem effects and screen cells, not just labels or a final screenshot. Keep raw captures outside the repo and record accepted differences explicitly. These are future gates: there is no Cargo manifest or running binary at this design baseline.

## Decisions and remaining measurements

| Question | Disposition or next measurement |
| --- | --- |
| What counts as availability for hosted review, remote sessions, billing or organization-specific features? | Use an authorized equivalent with a tested account/capability contract. Until one exists, mark the surface **blocked**; do not simulate the feature or count it as verified. |
| Must independent profiles share private on-disk formats? | No automatic migration or sharing. Match explicit public import/export and script interfaces where compatible with independent identity. Review any integration that requires consuming another application's private data as a separate exception. |
| How should scripts distinguish identical Model IDs? | Use `--model <provider-id>::<model-id>`. An ambiguous bare ID fails without dispatch; a bare ID that the active Provider serves resolves there ([ADR 0036](../docs/adr/0036-one-model-resolver-for-print-and-interactive-modes.md)). |
| What if a headless run needs a permission or history-sharing decision? | A scoped tool policy may authorize an action. For history sharing, require explicit consent bound to this Session, revision and destination; a model flag is not consent. Without a supported response path, fail without sending or executing. Characterize encoding and exit status per mode. |
| What happens when measurements disagree with this design? | Keep the observed behavior, intended difference and proposed resolution separate. Block that contract until reviewed; do not adjust the baseline or weaken a trust rule to make a test pass. |

D0 accepts the selection, dispatch, ownership and delivery rules. It opens M0 characterization only. An implementation slice needs its own measured contracts or accepted differences and its prerequisites in the [delivery map](README.md).
