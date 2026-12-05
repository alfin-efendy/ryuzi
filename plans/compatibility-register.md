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

All 19 advertised root command entries map to these groups (aliases stay with their parent). The P numbers below refer to the [published delivery slices](ticket-breakdown.md), not completed work. C01 measures parsing, C03 measures discovery, and the relevant family measures the actual effect. A single fixture never closes a group.

| Group | Root entries | Child coverage to inventory |
| --- | --- | --- |
| Access (P06–P07, P12) | `auth`, `setup-token` | Login, logout, status; distinguish local credentials from remote account actions |
| Background Sessions (P35–P37) | `agents`, `attach`, `logs`, `respawn`, `rm`, `stop` / `kill` | List/observe vs modify lifecycle, IDs/names, running vs completed work |
| Policy (P02, P20, P27) | `accept-program`, `auto-mode` | Workspace approvals, policy inspection, scope and reset behavior |
| Diagnostics and data (P46–P47) | `doctor`, `import`, `purge` | Read-only vs destructive paths, input validation, confirmation, independent profile |
| Extensions and peers (P28–P33) | `mcp`, `plugin` / `plugins` | MCP add/get/list/remove, config/import, login/logout, project choices and serve; plugin discovery, marketplace, configure, enable, disable, install, update, remove, validation, testing and recovery |
| Connected capabilities (P42–P43) | `gateway`, `ultrareview` | Backend/account prerequisites, authorized requests, clean offline failure |
| Distribution (P44–P45) | `install`, `update` / `upgrade` | Installation target, version choice, update outcome, failure recovery |

### Root option coverage

Count one advertised row per option, not per alias. The names below identify cases; their values, short aliases, conflicts, defaults and exit behavior need individual fixtures. For example, accepting `--output-format` in the parser does not prove that a pipe receives the correct bytes.

| Group | Rows | Cases and distinguishing check |
| --- | ---: | --- |
| Launch and presentation (P01, P03–P04, P10, P47–P48) | 9 | `--help`, `--version`, `--bare`, `--brief`, `--verbose`, `--debug`, `--debug-file`, `--ax-screen-reader`, `--prompt-suggestions`: check channel, initialization effects and accessible output. |
| Workspace, context and settings (P02, P16–P17) | 9 | `--add-dir`, `--file`, `--settings`, `--setting-sources`, `--system-prompt`, `--append-system-prompt`, `--exclude-dynamic-system-prompt-sections`, `--system-prompt-snapshot`, `--autocompact`: verify selected sources, ordering and resulting request context. |
| Session and working tree (P14–P15, P36–P37, P41) | 9 | `--continue`, `--resume`, `--fork-session`, `--from-pr`, `--name`, `--session-id`, `--no-session-persistence`, `--worktree`, `--tmux`: check Session identity, workspace scope and on-disk effects. |
| Model capabilities and cost (P06, P08–P10) | 5 | `--model`, `--fallback-model`, `--effort`, `--betas`, `--max-budget-usd`: distinguish accepted input from Provider support and verify failure without unauthorized transfer. |
| Tool policy (P20–P25, P27) | 9 | `--tools`, `--allowed-tools`, `--disallowed-tools`, `--permission-mode`, `--permission-prompts`, `--restricted`, `--safe-mode`, plus two elevated-permission policy cases. Verify effective restrictions and denials with a recording tool adapter; parsing a policy request does not itself grant authority. |
| Extensions and agents (P04, P28–P32, P35) | 7 | `--agent`, `--agents`, `--mcp-config`, `--strict-mcp-config`, `--plugin-dir`, `--plugin-url`, `--disable-slash-commands`: vary discovery independently from trust and activation. |
| Print and stream records (P05, P18–P19, P30, P34–P35) | 8 | `--print`, `--input-format`, `--output-format`, `--json-schema`, `--include-hook-events`, `--include-partial-messages`, `--replay-user-messages`, `--forward-subagent-text`: compare record framing, order and invalid combinations. |
| Host and connected execution (P36–P43) | 10 | `--background`, `--cloud`, `--chrome`, `--no-chrome`, `--desktop`, `--ide`, `--environment`, `--remote-control`, `--remote-control-session-name-prefix`, `--teleport`: require suitable platform, ownership, backend and lifecycle evidence. |

## Slash-command discovery map

These are **literal descriptor names**, grouped once for measurement. The leading slash is omitted below. A name in this table must not automatically create a visible menu entry. Some describe internal, promotional or account-gated features. Computed names, aliases, contributed commands and platform-specific registrations require separate discovery.

| Family | Candidate names |
| --- | --- |
| Conversation and Session (P03, P14–P15, P26, P39) | `branch`, `btw`, `clear`, `copy`, `exit`, `export`, `fork`, `rename`, `restart`, `resume`, `rewind`, `session` |
| Context and workspace (P02, P16–P17, P22, P26, P46) | `add-dir`, `autocompact`, `cd`, `compact`, `context`, `diff`, `import`, `init`, `memory`, `pause-memory` |
| Presentation and navigation (P01–P04, P39–P40, P48) | `color`, `config`, `focus`, `help`, `keybindings`, `output-style`, `scroll-speed`, `status`, `statusline`, `terminal-setup`, `theme`, `tui`, `version`, `voice` |
| Model and access (P06–P12, P42) | `access`, `advisor`, `effort`, `fast`, `login`, `logout`, `model`, `privacy-settings`, `setup-bedrock`, `setup-vertex` |
| Actions and delegation (P20, P27, P35–P37) | `agents`, `auto-mode-setup`, `permissions`, `plan`, `sandbox`, `subtask`, `tasks` |
| Extension and workflow (P28–P33, P43) | `cloud-plugins`, `hooks`, `mcp`, `plugin`, `reload-plugins`, `reload-skills`, `skill-doctor`, `skills`, `workflow-launch-exec` |
| Connected experiences (P38–P43) | `artifacts`, `autofix-pr`, `chrome`, `design-consent`, `design-login`, `design-revoke`, `desktop`, `ide`, `install-github-app`, `install-slack-app`, `mobile`, `remote-env`, `teleport`, `ultraplan`, `ultrareview` |
| Account, reporting and diagnostics (P42–P43, P47) | `bug`, `extra-usage`, `feedback`, `heapdump`, `insights`, `passes`, `powerup`, `pro-trial-expired`, `project`, `rate-limit-options`, `release-notes`, `team-onboarding`, `upgrade`, `usage`, `usage-credits`, `use-case`, `wellbeing` |

## From inventory to verified behavior

**F01 entries characterized at piped EOF.** Each case was repeated in Windows Terminal with separate stdout/stderr pipes, color disabled and a fresh profile and workspace.

| Invocation | Observation | Limit |
| --- | --- | --- |
| [`--model` without a value](../fixtures/cli/missing-model-value.json) | Empty stdout, exact parser diagnostic on stderr, exit 1 | No Model selection or interactive UI exercised |
| [`--version`](../fixtures/cli/root-version.json) | One line on stdout: version, space, parenthesized display name and LF. Empty stderr, exit 0. No entries left in the observed directories. | Substitute Ryuzi's own package version and name, not the punctuation or line ending |
| [`--help`](../fixtures/cli/root-help.json) | Usage, then Arguments, Options and Commands; 66 option signatures and 19 command signatures in order. LF-terminated stdout, empty stderr, exit 0. No entries left in the observed directories. | The project fixture records structure, not third-party prose. No invocation of an advertised option, alias or command is implied. |

The two raw runs of each case matched without normalization. These are comparator observations, not verification of a Ryuzi binary.

For each reachable command, option or screen, record: family ID; mode/platform; exact preconditions; invocation/key sequence; resulting focus/state; output or file effects; cancel/error path; comparison fixture; and one status: **to characterize**, **characterized**, **verified**, **intentional difference**, or **blocked** with reason. A hidden descriptor stays a candidate until reachability is shown. A deliberate product-identity or auth difference points to the [parity decision](../docs/adr/0001-parity-contract.md), not a fabricated matching fixture.

Start with a fresh offline profile, then expand to populated Sessions, permission states, optional integrations and authorized accounts. Reconcile visible entries against this register in each environment. No whole-product percentage or parity claim can be derived from the counts above.
