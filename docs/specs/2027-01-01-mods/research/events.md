# events: which events can a mod hook in 2.1.358, what may a hook answer, and how do hooks chain?

> Research note of 2027-01-01 for [the spec of mods](../spec.md), which answers the questions at its end. `T/docs-358` holds the files that Claude Code 2.1.358 unpacks for its `plugin-authoring` skill, and `T/strings-2.1.358.txt` the strings of its executable. They are the vendor's and are not in this repository. The type file has the SHA-256 `f4267a79ac92217a5bd95d326197233728de96e9080a58e3d17052713aa43ed5`.

D = `T/docs-358/claude-code.d.ts-49630be7.txt`; R = `reference-ec7a1dc1.md`. E = `crates/ryuzi-engine/src`, U = `apps/cli/src/adapters/input/tui`.

## Answer
- 64 engine events, `engine.create` included (D:5852-7053; results D:7087-7533); 35 `classic.<Event>` (D:1910); every `$` call, answering `{value}` or `{deny}` (D:10279); plugin-noun methods (D:10147). `turn.step`, `process.spawn` and generator noun methods stream (D:19445).
- A hook is `($, e, next)`. `next(e)` runs the hooks beneath, then core; no `next` answers alone; `next({...e})` rewrites unpinned fields (R:15-16).
- Order: tiers `prepend, user, append, builtin, core`, outermost first (D:20815); one plugin's registrations nest in order (D:10190).
- A failed hook is skipped, so guards fail open without `.catch` (D:5845).
- Settings command hooks sit beneath function hooks: `next` on `classic.*`, `prompt.submit`, `tool.call` runs them (D:1910, D:6190, D:5855). Managed-settings deny comes first (D:5859).
- Ryuzi raises six settings events: SessionStart, UserPromptSubmit, PreToolUse, PostToolUse, PostToolUseFailure, Stop (E/application/hooks.rs:176; E/adapters/output/hooks.rs:382-446).

## Details for the spec

### Engine events
Keys: top-level fields of `e`. Not streaming unless marked. D:5852-7053.

| Event: when | Answer can | Matcher keys | Nearest in Ryuzi |
|---|---|---|---|
| tool.call: a tool is about to run | deny, `{result, context?}`, rewrite input | tool, input fields, agentId, requestMeta | E/application/tools/turn_loop.rs:594 |
| tool.check: permission verdict | `{decision, reason?}` allow/ask/deny | tool, input, tool_use_id, agentId, ceiling, isCeilingUnread, op, approver, isReadOnly | E/application/tools/permission_check.rs:702 |
| tool.judge: auto-mode classifier about to be asked | `{decision, reason?}` | as tool.check | none |
| tool.run: allowed, about to run (input pinned) | replace result, deny | as tool.call | E/application/tools/run.rs:124 |
| tool.describe: schema first rendered | description, isDeferred | tool, description, isDeferred, provider, mcpServer | E/application/tools/specs.rs:16 |
| tool.offer: before a loop's first request; at a call | `{isOffered}` | tool, provider, for, agentId, subagentType | E/application/chat.rs:2313 |
| turn.start: turn begins | observe | text, turnId, agentId | E/application/driver.rs:664 |
| turn.step (**stream**): model request | rewrite model/effort; chunks; answer without a request | turnId, index, model, effort, messageCount, agentId | E/application/driver.rs:1444 |
| turn.complete: turn ended | `{text}` shown under the answer | answer, durationMs, isAborted, turnId, agentId, usage, refusal fields | E/application/driver.rs:815 |
| prompt.submit: prompt submitted | rewrite text, add context, `{drop}` | text, command, isMeta, attachments, context, turnId, wait, origin | E/application/driver.rs:786 |
| prompt.fill: plugin writes the draft | rewrite, `{isFilled:false}` | text, mode, origin, decorations, cursor | U/composer.rs |
| prompt.suggest: dim suggestion proposed | rewrite, `{isShown:false}` | text, origin | none found |
| prompt.edit: person's edit | box text and cursor | origin, key, text, cursor, start, end, inputText | U/composer.rs |
| prompt.change: other box change | observe | text, cursor, origin | U/composer.rs |
| prompt.autocomplete: typing | add suggestion rows | text, cursor, token, start | U/mentions.rs:34 |
| prompt.section: each system section | text, or null drops | name, text | E/domain/context.rs:314 |
| prompt.compose: system prompt rendered | replace/reorder/drop sections | model, promptModel, surfaces, tools, outputStyle, traits | E/domain/context.rs:314 |
| prompt.context: first message's blocks | rewrite blocks | blocks, instructionFiles | E/domain/context.rs:102 |
| prompt.attachment: injected message | text, or null drops | per type (type, …) | E/domain/context.rs:137 (one kind) |
| prompt.mention: `@path` before read | other path, context, deny | mention, path, offset, limit, agentId | E/adapters/output/files.rs:538 |
| skill.prompt: skill expanded | `{text}` | skill, text, frontmatter, frontmatterProblem, source, pluginName, path | E/adapters/output/commands.rs:264 |
| attribution.text: commit/PR text composed | `{text}` | kind, text | E/domain/context.rs:137 |
| command.run: slash command | rewrite args, answer `{text}` | command, args, origin, presentation | U/skills.rs:255; print.rs:754 |
| command.describe: listing | description, argumentHint, isHidden | command, description, argumentHint, isHidden, immediate, provider | U/menu.rs:61 |
| config.set: /config row changing | clamp value, deny | key, value, previous, provider, origin | none found |
| config.describe: row listed | label, description, isHidden | key, label, description, isHidden, provider | none found |
| agent.offer: type offered | `{isOffered}` | agent, description, source, provider, agentId | E/application/tools/agent.rs:445 |
| agent.spawn: subagent about to start | model, deny | tool_use_id, prompt, description, subagentType, provider, model, parentModel, parentAgentId, permissionMode, background, fork, isTeammate, workflow, resume, name, cwd | E/application/tools/agent.rs:4299 |
| agent.report: report to parent | `{text}`, `{consumed}` | agentId, parentAgentId, copiedTo, subagentType, provider, status, text | E/application/tools/agent.rs:2589 |
| session.start: once per plugin load | observe; awaited | cwd, surface, isInteractive | E/application/driver.rs:687 |
| session.receive: delivery arrives | rewrite, `{consumed}` | origin, text, event, agentId | U/conversation/peers.rs:67 |
| session.send: message leaving | rewrite text/to, refuse | to, text, origin, agentId | E/application/tools/messaging.rs:1479 |
| session.append: each kept row | rewrite content only | message, door, origin, uuid, agentId | E/application/driver.rs:443 |
| session.compact: before compaction | rewrite messages/instructions, `{skip}` | trigger, agentId, instructions, messages | E/application/chat.rs:1762, 3237 |
| session.load: resume, clear, branch, rewind | `{skip}` | id, messages | U/resume.rs:24, U/rewind.rs |
| session.attach: remote client joins | observe | surface, clientId, viewport | none |
| session.detach: client leaves | observe | surface, clientId, reason | none |
| session.measure: after a turn, rate-limit moves | observe | context, rateLimits, cost, promptCache, changed | U/status_line.rs |
| session.stop: person presses Stop | observe | isTurnRunning, source, via | none found (interrupt path not traced) |
| session.state: busy/waiting/idle | observe | status, waitingFor | none found |
| session.end: exit, /clear, resume | observe | reason, sessionId, resume | none (SessionEnd is only a known name, E/adapters/output/settings/hooks.rs:29) |
| ui.render: component drawn | return, wrap or replace tree; rewrite props | surface, component, requestId, plugin, viewport, props | U/view.rs:2452 |
| ui.resolve: element table at load | restyle or drop elements | surface, component | none |
| ui.press / ui.input / ui.select: own controls | take, rewrite value, pass | plugin, element, component, requestId, surface, value, kind, link | none |
| ui.message / ui.fault: `Client` posts / fails | next props / observe | surface, component, requestId, element, module, data, phase, reason | none |
| ui.pointer: backdrop click | observe | surface, component, requestId, scene, type, x, y | none |
| ui.scroll / ui.focus: pane or band | move, deny | component, requestId, offset, by, bodyRows, contentRows, plugin, element, origin | none |
| ui.key: key before the screen acts | pass, swap action, take | component, requestId, plugin, action, key, ctrl, shift, meta | U/keys.rs |
| ui.tip: spinner tip due | `{id}`, own tip, none | candidates | E/adapters/output/settings.rs:1220 |
| ui.offer: upsell or suggestion | `{isShown}` | kind, place, id | none |
| vcs.detect | working copy or null | path | E/adapters/output/git.rs:21 |
| vcs.diff | `{base, files}`, unknown | path, vcs, base, paths, isStatOnly | E/domain/working_diff.rs |
| vcs.isolate: copy needed | own path, deny | name, from, for, agentId, parentAgentId, base | E/application/tools/agent.rs:3578 |
| vcs.list / status / release | copies; changes; released or kept | path, name, vcs, since, agentId, isDiscard, reason | E/application/tools/worktree.rs; E/domain/worktree.rs |
| telemetry.log / mark: hooked by name only | rewrite, deny | to, record fields; feature, kind, reason, props | none |
| plugin.register: module about to join | `{allow}` or `{refuse}` | name, tier, root, version, provenance, requiredByOrganization, uses, provides, unread, hosts | none |
| engine.create: `$` being built | add or withhold nouns | plugins | none |

### Classic events
Keys are the stdin fields. All but PreToolUse may answer `block`, `preventContinuation`, `stopReason` and the extras (D:1930-2055). None stream.

| `classic.` event | Extra answer | Ryuzi |
|---|---|---|
| PreToolUse | allow/ask/deny, updatedInput, context | E/application/driver.rs:841 |
| PostToolUse | context, replaced output | E/adapters/output/hooks.rs:445 |
| PostToolUseFailure | context | E/adapters/output/hooks.rs:445 |
| UserPromptSubmit | context, sessionTitle, suppressOriginalPrompt | E/application/driver.rs:786 |
| SessionStart | context, initialUserMessage, sessionTitle, watchPaths, reloadSkills | E/application/driver.rs:687 |
| Stop | context | E/application/driver.rs:815 |
| UserPromptExpansion | context, suppressOriginalPrompt | none |
| PostToolBatch | context | none |
| PermissionRequest | decision | none |
| PermissionDenied | retry | none |
| PreModelSwitch | permissionDecision, reason | none |
| PostModelSwitch | context | none |
| Setup | context | none |
| SubagentStart | context | none |
| SubagentStop | context | none |
| MessageDisplay | displayContent | none |
| WorktreeCreate | worktreePath (deprecated) | none found |
| SessionEnd, StopFailure, Interrupt, Notification, PreCompact, PostCompact, TeammateIdle, TaskCreated, TaskCompleted, Elicitation, ElicitationResult, ConfigChange, InstructionsLoaded, WorktreeRemove, CwdChanged, FileChanged, DirectoryAdded, PreSkillShellCommand | none | none |

### `$` call events (methods: see the nouns note)
`model.*`, `audio.*`, `mcp.*`, `session.*` reads, `turn.abort`, `prompt.read/paint`, `tool.list/register`, `command.list/register`, `config.list`, `agent.list/limits/register/call`, `ui.*` calls, `theme.*`, `fs.*`, `store.*`, `state.*`, `clock.*`, `http.fetch`, `process.*` (`spawn` streams), `settings.read`, `env.*`, `wasm.compile`. Keys: the call's argument.

### Chain rules
- Patterns `*`, `ns.*`, `!name`: none hears `tool.run` or `ui.key`; `*` skips telemetry (D:10155-10200).
- Matchers: partial object; `===`, RegExp, array any-of (D:8820-8850). `plugin` defaults to the hook's own.
- `e` is frozen. A `$` call skips the calling hook (D:7571). A person's hooks do not hear an organization mod's calls.
- `next` twice: `tool.call` runs again; second `tool.run` gets `{deny}`; `tool.judge` asks once; `engine.create` reuses the first; a stream opens anew.
- Returning with `next` pending aborts what runs beneath; a deny after `next` undoes nothing.
- `next.to(e, tier)` skips links (managed only).
- Tool order: tool.call → classic.PreToolUse (around command hooks) → tool.check → tool.judge → ask → tool.run → PostToolUse (D:5877-5925; 2.1.337 chunk-z06b77c0).
- Command hooks' results fold: last write wins, contexts concatenate (D:1915).

### Time limits (per hook, own time; `next` and `$` waits excluded; D:7930)
- 10 s (40 s without JIT); `.catch` 1 s (15 s); linger after abort 5 s. 2.1.337 has 10 s and 5 s (chunk-m08kkaxf).
- `$` hold caps: `ui.render`, `tool.list` 30 s; `plugin.register` 10 s; tool events 20 min. `engine.create` none.
- `turn.start` holds an agent's first request 3 s; `ui.key` 50 ms; `session.end` 1.5 s for the whole chain (D:17421).

### Faults
- Throw, overrun or wrong shape: `.catch` answers, else skipped. Before `next`, the chain beneath runs instead; after it, that result stands (D:1746, D:5845; 2.1.337 chunk-m08kkaxf).
- Mid-stream, the stream is "left where it stood" (R:23).
- An `engine.create` fault unloads the plugin (D:7045).
- 2.1.337: ignoring the abort signal repeatedly, or crashing the worker, unloads mods (chunk-apeq4vjx).
- Reported as a dim transcript line in hot-reload sessions, else in the debug log (R:130-133).

### Print mode and SDK
- Mods load in `-p` and SDK hosts (R:125-132); `session.start` fires with `surface: null`; a missed `classic.SessionStart` replays (D:6831, D:18489).
- With no surface, hooks, tools and commands run and nothing is drawn (D:16608): tool, turn, prompt assembly and submit, command, agent and session start/end/append/compact events apply.
- Absent in `-p` (no box or screen): prompt.edit/change/autocomplete, ui.key/tip/offer. ui.render and its events, and session.attach/detach, need a surface, which an SDK host has only after attaching one. `prompt.fill/suggest` are refused headless.
- `session.stop` fires headless even with no turn (D:6943). `session.end` fires when a `-p` run finishes (`other`).

## Not found
- Order within one tier: list order, managed first (D:5818); 2.1.337 also reorders by dependencies (`Z3e`, `fIo`), not traced.
- Print-mode behaviour per event: not tried; the absent list is partly inferred.
- Ryuzi "none found" means grep found nothing.
- 10 s or 40 s in 2.1.358's build: not tried (changelog C1128, no JIT since 2.1.339, suggests 40 s).

## Questions for the user
- Several events have no Ryuzi counterpart (auto mode, remote surfaces, telemetry, hosted offers). Should a mod's hook on them load and never fire, or be reported?
- `classic.*` covers 35 events and Ryuzi raises six. Does the mods spec build the rest, or wait for F10?
