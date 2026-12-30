# 0065. Start user-scope and local-scope tool servers without a question

- Status: accepted
- Date: 2026-12-17
- Decided by: not recorded
- Kind: parity (agent's call)
- Deviates from reference: no
- Spec: none
- Amends: 0052
- Amended by: none
- Superseded by: none

## Context

This extends ADR 0052: the servers the user configured outside the Workspace's files are the state file's user and local scopes. The project's `.mcp.json` servers keep its approval rule, and the interactive trust answer gates every server before any starts.

## Decision

In print mode the tool servers saved in the user scope and the local scope start at launch with no question, also in a Workspace that was never trusted. They are read only from the person's own state file (`RYUZI_CONFIG_DIR` or the profile's `.ryuzi.json`): the user scope under `mcpServers`, the local scope under the Workspace's entry in `projects`. The Workspace's `.mcp.json` servers keep the rule of [ADR 0052](0052-do-not-run-untrusted-hooks-or-project-servers-in-print-mode.md): a trusted print run starts them and an untrusted one withholds them with the notice, and the settings that name `.mcp.json` servers do not concern the saved scopes. In the interactive shell the saved stdio servers start only after the trust dialog is answered, with no question about them; nothing starts before the answer, and with trust declined nothing starts. `--strict-mcp-config` keeps the saved servers from starting in both modes and leaves only the command line's.

One declaration is kept per name: the local scope's over the project's over the user's, and the command line's over all. The scopes keep the order user, project, local; a command-line server is listed with the command line's servers. The state file is read through the same local-scope key `ryuzi mcp add -s local` writes. An unreadable state file or a scope's entry that is not an object gives no server of that scope; an entry that is not a declaration (not an object, a stdio entry without `command`, an unknown `type`) hides no server of the same name in another scope, while a saved stdio declaration with a member the reader does not know or a remote declaration with an empty `url` hides a same-named user-scope entry and neither starts (known, kept).

**Amended 2026-12-30 — the shell starts HTTP servers too.** The shell reads the entries of the state file, of `.mcp.json` and of a plugin with the reader print mode uses, so a Streamable HTTP server (`http`) starts in both modes. The trust answer gates it, and the approval of a `.mcp.json` entry, as they gate a stdio server. One that cannot be reached leaves the notice of a server that failed to start. An entry of a type that neither mode starts from a file (`sse`, `streamable-http`, `ws`) is still left out without a word.

## Options not chosen

None recorded.

## Consequences

None recorded.

## Evidence

Evidence: `tests/fixtures/protocols/mcp-scopes-print.json`, `ms-user-print.json`, `ms-local-print.json`, `ms-user-untrusted-print.json`, `ms-local-untrusted-print.json` and the `ms-*-120x40.json` recordings, replayed by `apps/cli/tests/print/mcp_scopes.rs` and `apps/cli/tests/terminal_mcp.rs`; unit tests in `crates/ryuzi-engine/src/adapters/output/mcp.rs` (`the_scopes_stand_in_the_order_user_project_local`, `one_name_in_two_scopes_is_the_later_scopes_declaration`, `a_shell_launch_starts_one_declaration_of_a_name`, `a_shell_launch_leaves_out_what_it_cannot_start`, `a_saved_entry_that_is_no_declaration_hides_no_server`, `a_declaration_without_args_has_no_arguments`) and `crates/ryuzi-engine/src/adapters/output/peers.rs`. Open: the order of the deferred tools across servers, the place of a command-line winner and the local-scope key inside a repository, and the points in the compatibility register.
