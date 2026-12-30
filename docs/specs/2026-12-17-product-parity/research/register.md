# Compatibility register

This register maps the **scope to design and verify**, not a list of finished features. A local, isolated help invocation advertised 19 root command entries and 66 option rows. The auth, plugin, MCP and background-agent help entry points were also checked. Separately, static inspection of one command bundle identified 94 distinct literal command names and 10 nonliteral name descriptors. Packaged type declarations identify additional tool, hook and protocol families. No interactive, account, tool-execution or hosted behavior was established by those checks.

Evidence classes: **help** = advertised in that invocation; **descriptor** = present in static metadata, potentially hidden or conditional; **schema** = a declared interface, not proof of availability; **decision** = an intentional Ryuzi contract. Runtime comparison and authenticated coverage remain open. Keep raw captures, external revision identifiers and machine-specific paths outside this repository.

## Product surfaces

| ID | Surface and scope | Minimum contract to prove |
| --- | --- | --- |
| F01 | **CLI and pipes** (help): positional prompt, option/alias parsing, help/version, print mode, text/structured stdin, output formats, schemas, debug and exit behavior | A script can consume stdout, stderr and status independently; malformed arguments, EOF and interrupted streams produce the expected outcomes. |
| F02 | **Terminal UI** (help, descriptor): first run/trust, classic and fullscreen views, history, composer, dialogs, theming, accessibility, keyboard/paste, resize and terminal restoration | Golden frames and pseudo-terminal interaction for startup, scrolling, edit, cancel, resize, stream and clean exit. |
| F03 | **Commands and discovery** (descriptor): slash parsing, aliases, inline args, completion, selection, availability, disabled commands, mentions and help | Same input and capabilities expose the right choices and action; dismissed controls preserve draft and do not become chat. |
| F04 | **Provider access** (decision, help): API keys, eligible account flows, status/logout, catalog, availability, Default Model, model change and history consent | Verify actual request destination and absence of history on login. Protected storage, missing defaults, cancelled auth and unavailable Models have explicit results. |
| F05 | **Turn runtime** (help, schema): prompts, streamed blocks, tool intents/results, usage, effort, budgets, interrupts, errors and supported fallback | Observe intermediate output and exactly one terminal outcome. A failed request cannot silently send a conversation elsewhere. |
| F06 | **Session lifecycle** (help, descriptor): new/clear, named Sessions, continue/resume, fork, diff/rewind, copy/export, persistence opt-out and recovery | Restart, fork and restore in a disposable workspace. Check ancestry, selection, conversation vs file effects, and what is persisted. |
| F07 | **Context** (help, descriptor): workspace and added roots, `AGENTS.md`, attachments, prompt sources, memory, context inspection and compaction | Inspect the constructed request and effective sources, not only the token counter. Confirm compaction and isolation across workspaces. |
| F08 | **Tools and authorization** (schema, help, descriptor): file read/search/edit/write, notebook edits, shell/process tools, approved network tools, questions, task tools, plan and permission dialogs | Exercise allow/deny/cancel/failure paths in disposable fixtures; compare results and actual side effects. External input never grants authority. |
| F09 | **Configuration and policy** (help, descriptor): user/project/managed settings, source filters, permission rules, sandbox, trust, output style and diagnostics | Verify precedence, origin, invalid config, restricted operation and absence of unintended cross-project state. |
| F10 | **Extension lifecycle** (help, descriptor, schema): plugins, marketplaces, skills, prompt commands, hooks, reload, enable/disable, validation and failure isolation | Install a project-owned test extension, invoke it within granted scope, handle a broken hook, then disable/remove and verify cleanup. |
| F11 | **Protocols** (help, schema): MCP client/server lifecycle and auth, structured control messages and SDK-facing streaming/permission events | Negotiate with a fixture peer, test unsupported capabilities, cancellation, malformed frames, disconnect and reconnect. Verify public wire contracts separately from internal events. |
| F12 | **Delegation and background work** (help, descriptor): agent definitions, bounded subtasks, background Session handles, attach, logs, worktrees, stop/remove and restart | Start owned test work, detach/reattach, observe output once, stop, and verify process/workspace cleanup and permission limits. |
| F13 | **Host integrations** (help, descriptor): IDE, desktop/browser handoff, terminal setup, clipboard, mobile and voice where available | Check presence and absence of each dependency, user authorization, handoff target, return to the Session and helpful failure. |
| F14 | **Hosted and organizational features** (help, descriptor): remote sessions/environments, account quotas, projects, gateways, reviews, sharing and enterprise policy | Require an authorized equivalent and test account for positive proof. Without one, track as blocked or gated, not implemented by a local mock. |
| F15 | **Distribution and support** (help): install/update, health checks, migrations/import, data removal, platform-specific packaging and support reports | Test a clean install, failure/rollback, explicit data scope and uninstall in isolation. Local help must remain usable without a connected account. |

## CLI inventory map

All 19 advertised root command entries map to these groups (aliases stay with their parent). F01 measures parsing, F03 measures discovery, and the relevant family measures the actual effect. A single fixture never closes a group.

| Group | Root entries | Child coverage to inventory |
| --- | --- | --- |
| Access | `auth`, `setup-token` | Login, logout, status; distinguish local credentials from remote account actions |
| Background Sessions | `agents`, `attach`, `logs`, `respawn`, `rm`, `stop` / `kill` | List/observe vs modify lifecycle, IDs/names, running vs completed work |
| Policy | `accept-program`, `auto-mode` | Workspace approvals, policy inspection, scope and reset behavior |
| Diagnostics and data | `doctor`, `import`, `purge` | Read-only vs destructive paths, input validation, confirmation, independent profile |
| Extensions and peers | `mcp`, `plugin` / `plugins` | MCP add/get/list/remove, config/import, login/logout, project choices and serve; plugin discovery, marketplace, configure, enable, disable, install, update, remove, validation, testing and recovery |
| Connected capabilities | `gateway`, `ultrareview` | Backend/account prerequisites, authorized requests, clean offline failure |
| Distribution | `install`, `update` / `upgrade` | Installation target, version choice, update outcome, failure recovery |

### Root option coverage

Count one advertised row per option, not per alias. The names below identify cases; their values, short aliases, conflicts, defaults and exit behavior need individual fixtures. For example, accepting `--output-format` in the parser does not prove that a pipe receives the correct bytes.

| Group | Rows | Cases and distinguishing check |
| --- | ---: | --- |
| Launch and presentation | 9 | `--help`, `--version`, `--bare`, `--brief`, `--verbose`, `--debug`, `--debug-file`, `--ax-screen-reader`, `--prompt-suggestions`: check channel, initialization effects and accessible output. |
| Workspace, context and settings | 9 | `--add-dir`, `--file`, `--settings`, `--setting-sources`, `--system-prompt`, `--append-system-prompt`, `--exclude-dynamic-system-prompt-sections`, `--system-prompt-snapshot`, `--autocompact`: verify selected sources, ordering and resulting request context. |
| Session and working tree | 9 | `--continue`, `--resume`, `--fork-session`, `--from-pr`, `--name`, `--session-id`, `--no-session-persistence`, `--worktree`, `--tmux`: check Session identity, workspace scope and on-disk effects. |
| Model capabilities and cost | 5 | `--model`, `--fallback-model`, `--effort`, `--betas`, `--max-budget-usd`: distinguish accepted input from Provider support and verify failure without unauthorized transfer. |
| Tool policy | 9 | `--tools`, `--allowed-tools`, `--disallowed-tools`, `--permission-mode`, `--permission-prompts`, `--restricted`, `--safe-mode`, plus two elevated-permission policy cases. Verify effective restrictions and denials with a recording tool adapter; parsing a policy request does not itself grant authority. |
| Extensions and agents | 7 | `--agent`, `--agents`, `--mcp-config`, `--strict-mcp-config`, `--plugin-dir`, `--plugin-url`, `--disable-slash-commands`: vary discovery independently from trust and activation. |
| Print and stream records | 8 | `--print`, `--input-format`, `--output-format`, `--json-schema`, `--include-hook-events`, `--include-partial-messages`, `--replay-user-messages`, `--forward-subagent-text`: compare record framing, order and invalid combinations. |
| Host and connected execution | 10 | `--background`, `--cloud`, `--chrome`, `--no-chrome`, `--desktop`, `--ide`, `--environment`, `--remote-control`, `--remote-control-session-name-prefix`, `--teleport`: require suitable platform, ownership, backend and lifecycle evidence. A use of `--cloud`, `--environment`, `--remote-control` or `--teleport` that would contact the comparator's hosted service reports the option unavailable in Ryuzi ([ADR 0022](../../../adr/0022-substitute-hosted-service-spans-in-hidden-option-messages.md)). |

## Slash-command discovery map

These are **literal descriptor names**, grouped once for measurement. The leading slash is omitted below. A name in this table must not automatically create a visible menu entry. Some describe internal, promotional or account-gated features. Computed names, aliases, contributed commands and platform-specific registrations require separate discovery.

| Family | Candidate names |
| --- | --- |
| Conversation and Session | `branch`, `btw`, `clear`, `copy`, `exit`, `export`, `fork`, `rename`, `restart`, `resume`, `rewind`, `session` |
| Context and workspace | `add-dir`, `autocompact`, `cd`, `compact`, `context`, `diff`, `import`, `init`, `memory`, `pause-memory` |
| Presentation and navigation | `color`, `config`, `focus`, `help`, `keybindings`, `output-style`, `scroll-speed`, `status`, `statusline`, `terminal-setup`, `theme`, `tui`, `version`, `voice` |
| Model and access | `access`, `advisor`, `effort`, `fast`, `login`, `logout`, `model`, `privacy-settings`, `setup-bedrock`, `setup-vertex` |
| Actions and delegation | `agents`, `auto-mode-setup`, `permissions`, `plan`, `sandbox`, `subtask`, `tasks` |
| Extension and workflow | `cloud-plugins`, `hooks`, `mcp`, `plugin`, `reload-plugins`, `reload-skills`, `skill-doctor`, `skills`, `workflow-launch-exec` |
| Connected experiences | `artifacts`, `autofix-pr`, `chrome`, `design-consent`, `design-login`, `design-revoke`, `desktop`, `ide`, `install-github-app`, `install-slack-app`, `mobile`, `remote-env`, `teleport`, `ultraplan`, `ultrareview` |
| Account, reporting and diagnostics | `bug`, `extra-usage`, `feedback`, `heapdump`, `insights`, `passes`, `powerup`, `pro-trial-expired`, `project`, `rate-limit-options`, `release-notes`, `team-onboarding`, `upgrade`, `usage`, `usage-credits`, `use-case`, `wellbeing` |

## From inventory to verified behavior

Two rules apply to every entry below. Interactive cases ran on the inbox Windows console host (conhost); until F15's platform certification, that is the S2 comparison terminal, an accepted harness limitation ([ADR 0001](../../../adr/0001-parity-contract.md)), and each "Windows Terminal itself" limit below belongs to F15's platform certification. File lists are compared by the state after exit and the files a user sees as product data; the comparator's transient files (`claude/fswatch-probe-{hex12}/probe`, `sessions/{pid}.{hash}.key`, `sessions/{pid}.json` during a launch) and the timing of writes are recorded but not compared ([ADR 0015](../../../adr/0015-compare-persistent-files-not-transient-ones.md), D13). After a print run, the probe's two entries remain only when the process exits before the probe removes itself. The removal comes at least 300 ms after the probe's rewrite and later when the process is busy, so an exit 300 ms or more after the probe's creation can go either way ([file-watch probe timing](../../../../tests/fixtures/print/file-watch-probe-timing.json)). In the temporary directory the comparator's empty `claude/` is compared as Ryuzi's empty `ryuzi/`, the only entry Ryuzi leaves there after exit; the comparator's `claude/{hex16}/{sessionId}/` tree after a tool call is a deliberate difference ([ADR 0019](../../../adr/0019-leave-at-most-an-empty-ryuzi-temporary-directory.md), D17). The comparator creates `claude/` under TEMP, under TMP when TEMP is absent, and directly under `CLAUDE_CODE_TMPDIR` when that is set ([temporary-directory order](../../../../tests/fixtures/print/temporary-directory-order.json)). When neither TEMP nor TMP is set, an empty value counting as unset, it creates `claude/` under `SystemRoot\temp`, else under `windir\temp`, creating a missing `temp` with it. With neither of those set, it uses the relative `undefined\temp` of the working directory ([temporary root without TEMP or TMP](../../../../tests/fixtures/print/temporary-root-without-temp-or-tmp.json), measured with both variables pointed into the run's own directories, evidence `09c4fbb8`). Ryuzi follows the first two steps ([ADR 0031](../../../adr/0031-without-temp-or-tmp-use-systemroot-temp.md), D28). It never creates `undefined\temp`: with none of TEMP, TMP, `SystemRoot` or `windir` set it creates no temporary directory, and an operation that needs one fails with one stderr line naming those variables, a deliberate difference ([ADR 0033](../../../adr/0033-without-any-temporary-root-variable-create-none.md), D30).

**Network note (owner edit, 2026-12-08).** SSH does not use `HTTPS_PROXY`. Comparator runs with git on `PATH` before wave 8 may have attempted `ssh git@github.com` outside the refusing proxy, for the official marketplace install ([warm-up marketplace record](../../../../tests/fixtures/discovery/warmup-marketplace-record-120x40.json)); whether any such connection opened is unverified. Git runs before wave 7, and an earlier ticket's wave 7 git cases (`86d3c667`, `53c4d5d6`, `72a1d676`, `c3e1fd9c`, `4ebadf88`), set no SSH stub. From wave 8, every comparator run with git on `PATH` sets `GIT_ALLOW_PROTOCOL=file`, `GIT_TERMINAL_PROMPT=0` and a `GIT_SSH_COMMAND` stub that logs its arguments and exits non-zero.

For each reachable command, option or screen, record: family ID; mode/platform; exact preconditions; invocation/key sequence; resulting focus/state; output or file effects; cancel/error path; comparison fixture; and one status: **to characterize**, **characterized**, **verified**, **intentional difference**, or **blocked** with reason. A hidden descriptor stays a candidate until reachability is shown. A deliberate product-identity or auth difference points to the [parity decision](../../../adr/0001-parity-contract.md), not a fabricated matching fixture.

Start with a fresh offline profile, then expand to populated Sessions, permission states, optional integrations and authorized accounts. Reconcile visible entries against this register in each environment. No whole-product percentage or parity claim can be derived from the counts above.

**Known differences recorded on 2026-12-17.** These entries record the differences from the comparator that the batches of 2026-12-17 add or close. *Closed* marks an earlier open point that a later batch settles as stated; the rows above point here.

**Known differences recorded on 2026-12-18.** These entries record the differences from the comparator that the batches of 2026-12-18 add or close. *Closed* marks an earlier open point that a later batch settles as stated; the rows above point here.
