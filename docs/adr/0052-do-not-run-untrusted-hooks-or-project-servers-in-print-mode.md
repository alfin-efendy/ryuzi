# 0052. Do not run an untrusted workspace's hooks or project servers in print mode

- Status: accepted
- Date: 2026-12-12
- Decided by: as an owner ruling, given by the owner in person
- Kind: deliberate difference. It extends [ADR 0006](0006-ignore-untrusted-routing-settings-in-print-mode.md) and reverses one bullet of [ADR 0037](0037-keep-protocol-keys-and-substitute-product-values.md).
- Deviates from reference: yes: print mode runs nothing that an untrusted workspace's own files declare
- Spec: f09/R38; f11/R5
- Amends: 0006; 0037
- Amended by: none
- Superseded by: none

## Context

Source: D54 in the wave 9 report.

In a workspace that was never trusted, the comparator's print mode runs the project's hooks and starts the server that its `.mcp.json` declares, as in a trusted one ([hooks and servers before trust](../../tests/fixtures/settings/hooks-and-mcp-before-trust-120x40-and-print.json), evidence `0144fd6d-0b43-45b6-8330-4daa1c738d5a`, case `print-untrusted`). The SessionStart, UserPromptSubmit, PreToolUse and Stop hooks ran, and the server answered `initialize` and `"tools/list"`. The server got the comparator's whole environment, the API key included, and hooks get the same in the trusted runs that measured it. The run withheld only the project's `permissions.allow` entry, with one stderr notice, and wrote no trust record. Interactively, nothing of the folder runs before the trust answer.

## Decision

**The ruling.** In print mode, Ryuzi runs nothing that an untrusted workspace's own files declare.

- **Hooks.** Hooks declared in the project file (`.ryuzi/settings.json`) and in the local file (`.ryuzi/settings.local.json`) do not run. Hooks from the user's own file, from managed settings and from the command line run as in a trusted workspace.
- **Project servers.** A server that `.mcp.json` declares is not started. Servers that the user configured outside the workspace's files, and servers named on the command line, start as in a trusted workspace.
- **The notice.** For each file, one stderr line says what was withheld, in the form of the notices Ryuzi prints for withheld allow rules ([ADR 0005](0005-project-settings-under-ryuzi-directory.md)):
  - `Ignoring {n} hooks from .ryuzi/settings.json: this workspace has not been trusted. Run Ryuzi interactively here once and accept the trust dialog, or set projects["{key}"].hasTrustDialogAccepted: true in {state file}.`
  - `Ignoring {n} MCP servers from .mcp.json:` and the same remedy.
  - `{n}` counts hook commands or servers, and the noun is singular for one.
- **The run goes on.** Its reply and exit status are those of a run without these hooks and servers. No trust record is written.
- **Trust is the remedy.** A workspace becomes trusted as ADR 0005 says: through the trust dialog, or through the record that the notice names. From then on, print mode runs its hooks and starts its servers as the comparator does.

Rationale: a hook or a server is a command that the repository chooses. It runs with the user's rights and receives the environment, which holds the user's API keys. A print run never asks for trust, so in a fresh clone the comparator's behavior runs a stranger's command before the user has agreed to anything. ADR 0006 already withholds the settings that could send a prompt or a credential elsewhere, on the [design](../specs/2026-12-17-product-parity/spec.md#data-recovery-and-trust)'s rule that a workspace preference cannot grant itself broader access. A hook or server that runs defeats that protection, because it can read the same credentials itself. The cost is small. A workspace that the user has opened interactively is trusted, so only fresh clones and automation on them differ, and the notice names the remedy.

**Amended 2026-12-17 — the interactive shell runs the tool hooks after the trust answer.** The shell runs the PreToolUse, PostToolUse and PostToolUseFailure command hooks around each tool call of a Turn, as print mode runs them. It reads them once at launch, after the trust dialog's answer: declining the trust dialog ends the shell, so a shell that runs is in a trusted Workspace. The user's hooks, the project's and local settings' hooks (the latter two only in a trusted Workspace), and the hooks of a plugin named at launch are read as print mode reads them, with `disableAllHooks` respected; a hook's environment names the shell's entrypoint (`RYUZI_ENTRYPOINT=cli`, where print mode names `sdk-cli`).

A hook's ask under PreToolUse is put to the person in the shell as the call's permission question with Yes and No only, for that one call and with nothing saved, also over an allow rule; print mode still refuses a hook's ask because nobody can be asked there. Where the check forms no question for a tool (the task tools and the Agent tool), the hook's ask is refused with the hook's reason; Glob and Grep form the read question, and AskUserQuestion and ExitPlanMode keep their own dialog. A call's permission decision is made on the rules as they stand after its PreToolUse hooks have ended, and a mode changed while the hooks run is checked again. A PreToolUse hook stopped by Esc or a replaced Turn never counts as a pass: its call does not run and is answered as rejected in the next request.

Esc while a PostToolUse hook runs stops the hook; the call it follows keeps its result. The notice when no shell program is found or a matcher cannot be tested is Ryuzi's own sentence (`Progress::not_run` in `crates/ryuzi-engine/src/application/hooks.rs`), shown as a transcript notice once per Session, and again at the first tool call after the Session identifier changes (/clear or a resume); print mode writes the same sentence to stderr. Unchanged: no shell program means no hooks run, and hooks are read once at launch.

**Amended 2026-12-19 — plugin hooks in print mode.** Print mode runs a loaded plugin's command hooks when the user or managed settings enable it or the command line names it with `--plugin-dir`. When only project or local settings enable it, print mode runs its hooks after trust. Before trust, the notice for the deciding settings file counts the plugin's hook commands together with the file's own commands. The plugin stays listed in `init`. See the installed case in [enabled plugins](../../tests/fixtures/extensions/enabled-plugins-and-disable-all-hooks-print.json) and the trust checks in `apps/cli/tests/plugins.rs`.

## Options not chosen

None recorded.

## Consequences

- ADR 0037's bullet "Project servers in untrusted print mode: parity" no longer holds for an untrusted workspace. The rest of it stays: in a trusted workspace, print mode starts a project server whether or not it was ever approved, and `disabledMcpjsonServers` keeps it from starting.
- The fixture stays the record of what the comparator does. Its `print-untrusted` case is this deliberate difference. Its trusted print cases and its interactive cases stay contracts: interactively nothing of the folder runs before the trust answer, and no hook runs until the MCP-server dialog is answered.
- Unchanged: the allow rules and additional directories that print mode withholds in an untrusted workspace (ADR 0005), and the routing keys that ADR 0006 withholds.
- The ticket that bounds a hook invocation delivers the hooks half and the ticket that configures and calls a peer as a client the server half. Each has the notice, and a test that no command of an untrusted workspace's hook or server is started in print mode.
- In machine-readable output, a withheld server is reported as the comparator reports one that `disabledMcpjsonServers` keeps from starting ([`--strict-mcp-config` and project servers](../../tests/fixtures/protocols/mcp-strict-and-project-servers-print.json)).
- The same rule covers anything else that an untrusted workspace's own files would make print mode run, when its ticket delivers it. A plugin that only those files enable is the example (the ticket that installs and removes a project-owned plugin). The owning ticket records it.
- A hook's typed permission decision ([ADR 0046](0046-keep-the-comparators-extension-vocabulary-under-ryuzis-names.md)'s owner edit for D58) applies only to hooks that run under this rule.
- Not measured, and not needed for this decision: whether a permission decision or another output of an untrusted project's hook takes effect in the comparator. In Ryuzi such a hook does not run. The extension-lifecycle characterization keeps the measurement as a record of the comparator.

## Evidence

Evidence: fixtures `extensions/pretooluse-refusal-and-hooks-panel-120x40.json` (hk-tty, rows 6 to 13), `extensions/pretooluse-ask-with-allow-rule-120x40.json` (prompt and Esc without rows 31 to 33) and `extensions/user-and-flag-hooks-untrusted-120x40-and-print.json` (hookEnvironment); offline tests in `apps/cli/src/adapters/input/tui/tests/shell_hooks.rs`, `crates/ryuzi-engine/src/adapters/output/hooks.rs` and `crates/ryuzi-engine/src/application/hooks.rs`, and `apps/cli/tests/terminal_hooks.rs`. Not measured: the open points in the compatibility register.
