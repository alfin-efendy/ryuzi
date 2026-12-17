# Ledger: F11 Peer and control protocols

Requirements: [spec.md](spec.md). Rules: product-parity R8 and R14.

Each open row names the work ticket that closes it, from [the ticket set](tickets/00-epic.md). A delivered row has no ticket cell, because ticket 01 of the set records it, and a deferred row is held by ticket 45.

| Requirement | State | Proof or gap | Ticket |
|---|---|---|---|
| R1 | partial | `apps/cli/tests/common/mcp.rs::allowed; apps/cli/tests/common/mcp.rs::invalid_config_options` gap: Ryuzi takes one file only and refuses JSON strings, several files and the entry fields it does not read (`apps/cli/tests/common/mcp.rs::inline` and `apps/cli/tests/common/mcp.rs::several` pin the refusals) | f11-peer-and-control-protocols/03 |
| R2 | delivered | `apps/cli/tests/print/mcp_scopes.rs::strict_starts_the_command_lines_servers_only; apps/cli/tests/print/mcp_scopes.rs::strict_without_a_command_line_file_starts_no_saved_server; apps/cli/tests/terminal_mcp.rs::project_mcp_strict_config_skips_dialog_and_start` | — |
| R3 | partial | `apps/cli/tests/print/mcp_scopes.rs::the_scopes_stand_in_the_order_user_project_local_command_line; apps/cli/tests/print/mcp_scopes.rs::local_wins_over_project; apps/cli/tests/terminal_mcp.rs::scope_servers_start_at_launch_without_dialog_replay_recordings` gap: plugin servers are listed last where the reference lists them before the user scope, and precedence in the shell is read from the code, not measured (research/register.md, "Tool server scopes and permissions") | f11-peer-and-control-protocols/04 |
| R4 | partial | `apps/cli/tests/terminal_mcp.rs::project_mcp_yes_use_replays_recording; apps/cli/tests/terminal_mcp.rs::project_mcp_two_new_servers_rejected_replays_recording; apps/cli/tests/common/mcp_project.rs::enabled` gap: the reference asks about several waiting servers in one multi-select dialog; Ryuzi asks once per server | f11-peer-and-control-protocols/05 |
| R5 | delivered | `apps/cli/tests/print/mcp_scopes.rs::an_untrusted_workspace_starts_user_and_local_servers_and_withholds_the_projects; apps/cli/tests/common/mcp_project.rs::two_withheld_even_with_settings_and_explicit_config` | — |
| R6 | partial | `apps/cli/tests/common/mcp.rs::allowed; apps/cli/tests/common/mcp.rs::early_exit_closes_peer; crates/ryuzi-engine/src/adapters/output/mcp.rs::discovery_and_initialize_describe_ryuzi; apps/cli/tests/terminal_mcp.rs::mcp_exit_closes_peer` gap: `tests/fixtures/protocols/mcp-client-faults-print.json` is compared by no test | f11-peer-and-control-protocols/06 |
| R7 | partial | `apps/cli/tests/mcp_http.rs::stateless; apps/cli/tests/mcp_http.rs::post_event_stream; apps/cli/tests/mcp_http.rs::status_500; apps/cli/tests/mcp_http.rs::malformed; apps/cli/tests/mcp_http.rs::expired_session_replays_the_refused_call_once; apps/cli/tests/mcp_http.rs::other_404s_do_not_repeat_the_call; apps/cli/tests/mcp_http.rs::forbidden_call` gap: the `streamable-http` type is not accepted from `--mcp-config`, and `tests/fixtures/protocols/mcp-http-stateless-tool-print.json` is compared by no test | f11-peer-and-control-protocols/07 |
| R8 | measured | `tests/fixtures/protocols/mcp-sse-legacy-print.json` gap: Ryuzi has no SSE client; only `mcp add --transport sse` writes such an entry | f11-peer-and-control-protocols/08 |
| R9 | unmeasured | gap: nothing records a WebSocket server, and Ryuzi has no WebSocket client | f11-peer-and-control-protocols/09 |
| R10 | partial | `apps/cli/tests/mcp_http.rs::expansion; apps/cli/tests/mcp_http.rs::fixed_authorization` gap: Ryuzi refuses `headersHelper`, which `tests/fixtures/protocols/mcp-http-headers-and-helper-print.json` records | f11-peer-and-control-protocols/10 |
| R11 | measured | `tests/fixtures/protocols/mcp-http-proxy-print.json; tests/fixtures/protocols/mcp-https-connect-403-print.json; tests/fixtures/protocols/mcp-http-proxy-407-print.json` gap: the MCP HTTP client follows no proxy variable | f11-peer-and-control-protocols/11 |
| R12 | partial | `apps/cli/tests/mcp_http.rs::timeout_cancels_in_the_same_session; apps/cli/tests/terminal_mcp.rs::mcp_stalled_lists_share_deadline` gap: `tests/fixtures/protocols/mcp-http-refused-retries-print.json` is compared by no test, and Ryuzi reads none of the timeout, batch, wait and discovery-cache variables | f11-peer-and-control-protocols/12 |
| R13 | delivered | `apps/cli/tests/common/mcp.rs::list_changed_over_stdio; apps/cli/tests/mcp_http.rs::declared_list_change_lists_again_during_the_call; apps/cli/tests/mcp_http.rs::list_change_of_an_undeclared_server_gets_no_reaction` | — |
| R14 | delivered | `crates/ryuzi-engine/src/adapters/output/mcp.rs::roots_list_during_a_request_has_one_uri_and_keeps_the_request_id` | — |
| R15 | unmeasured | gap: nothing records an elicitation; Ryuzi declares the capability and answers `elicitation/create` with -32601 | f11-peer-and-control-protocols/13 |
| R16 | measured | `tests/fixtures/protocols/mcp-large-result-print.json; tests/fixtures/protocols/mcp-image-result-print.json` gap: Ryuzi saves neither a large nor an image result | f11-peer-and-control-protocols/14 |
| R17 | partial | `apps/cli/tests/common/mcp.rs::rewritten_offers; apps/cli/tests/common/mcp.rs::server_tools_offered_when_tool_search_disallowed; apps/cli/tests/terminal_mcp.rs::scope_server_tools_are_offered_and_called_in_the_turn` gap: no description length cap and none of the discovery variables; Ryuzi refuses a server whose tool names would collide (`apps/cli/tests/common/mcp.rs::collision_on_stderr`), which the reference does not do | f11-peer-and-control-protocols/15 |
| R18 | measured | `tests/fixtures/protocols/mcp-slow-call-escape-120x40.json` gap: compared by no test | f11-peer-and-control-protocols/16 |
| R19 | measured | `tests/fixtures/protocols/mcp-stdio-tools-prompts-and-resources-print.json` gap: Ryuzi has none of the three resource tools | f11-peer-and-control-protocols/17 |
| R20 | unmeasured | gap: nothing records RefreshMcpTools, and Ryuzi does not have it | f11-peer-and-control-protocols/18 |
| R21 | partial | `apps/cli/tests/terminal_mcp.rs::mcp_panel_connected_replays_recording` gap: Reconnect, Enable, Disable and the arguments of `/mcp` (`tests/fixtures/protocols/mcp-panel-reconnect-and-disable-120x40.json`) and Authenticate past its first rows (`tests/fixtures/protocols/mcp-panel-authenticate-120x40.json`) | f11-peer-and-control-protocols/19 |
| R22 | partial | `apps/cli/tests/mcp_http.rs::sign_in_discovery; apps/cli/tests/mcp_http.rs::discovery_stops_at_foreign_origins_and_invalid_metadata` gap: registration, the callback, the token exchange, refresh and the protected store are not built, and nothing records the reference's `/token` request | f11-peer-and-control-protocols/21 |
| R23 | unmeasured | gap: nothing records `mcp login` or `mcp logout`; Ryuzi only knows their names | f11-peer-and-control-protocols/22 |
| R24 | unmeasured | gap: nothing records XAA, and Ryuzi does not have it | f11-peer-and-control-protocols/23 |
| R25 | partial | `apps/cli/tests/cli_mcp.rs::add_beside_another_project_peer_preserves_keys_and_literal_headers; apps/cli/tests/cli_mcp.rs::add_failed_replacement_leaves_the_original_and_no_temporary_file` gap: `-e`, `--client-id`, `--client-secret`, `--callback-port`, `-t` and `--transport stdio` are not parsed, and the options are read only in one fixed order before the name | f11-peer-and-control-protocols/24 |
| R26 | unmeasured | gap: nothing records `mcp add-json`; Ryuzi only knows its name | f11-peer-and-control-protocols/25 |
| R27 | measured | `tests/fixtures/protocols/mcp-cli-add-list-get-remove.json; tests/fixtures/protocols/mcp-cli-stdio-add-list-get-remove.json` gap: Ryuzi does not run `mcp list` or `mcp get` | f11-peer-and-control-protocols/26 |
| R28 | partial | `apps/cli/tests/cli_mcp.rs::remove_ambiguous_name_keeps_all_scopes; apps/cli/tests/cli_mcp.rs::remove_missing_lists_existing_names` gap: `-s` is refused | f11-peer-and-control-protocols/27 |
| R29 | unmeasured | gap: nothing records `mcp reset-project-choices`; Ryuzi only knows its name | f11-peer-and-control-protocols/28 |
| R31 | unmeasured | gap: nothing records the managed server lists or `managed-mcp.json`; Ryuzi accepts the keys as known and applies none | f11-peer-and-control-protocols/29 |
| R36 | measured | `tests/fixtures/protocols/mcp-serve-stdio.json` gap: Ryuzi has no MCP server | f11-peer-and-control-protocols/30 |
| R37 | unmeasured | gap: nothing records `mcp serve` over HTTP or `--result-format` | f11-peer-and-control-protocols/31 |
| R40 | measured | `tests/fixtures/protocols/stream-json-control-requests.json` gap: Ryuzi reads a `control_request` line as unsupported input and writes no `control_response`; `control_cancel_request` and malformed lines are not measured (the fixture's coverage) | f11-peer-and-control-protocols/02 |
| R41 | measured | `tests/fixtures/protocols/stream-json-control-requests.json` gap: no `initialize`; `--await-initialize` and `--initialize-fields` are not measured | f11-peer-and-control-protocols/32 |
| R42 | measured | `tests/fixtures/protocols/stream-json-control-requests.json` gap: no `interrupt` over the control protocol | f11-peer-and-control-protocols/33 |
| R43 | measured | `tests/fixtures/protocols/stream-json-control-requests.json` gap: no `can_use_tool` or `set_permission_mode`; `list_permission_rules` and the server override are not measured | f11-peer-and-control-protocols/34 |
| R44 | unmeasured | gap: nothing records `hook_callback` | f11-peer-and-control-protocols/35 |
| R45 | unmeasured | gap: nothing records `set_model`, `set_max_thinking_tokens` or `list_models` | f11-peer-and-control-protocols/36 |
| R46 | unmeasured | gap: nothing records the MCP control requests | f11-peer-and-control-protocols/37 |
| R47 | unmeasured | gap: nothing records an `sdk` server or `mcp_message` | f11-peer-and-control-protocols/38 |
| R48 | unmeasured | gap: nothing records the settings requests | f11-peer-and-control-protocols/39 |
| R49 | unmeasured | gap: nothing records the reload, root and folder requests | f11-peer-and-control-protocols/40 |
| R50 | unmeasured | gap: nothing records the Session requests | f11-peer-and-control-protocols/41 |
| R51 | unmeasured | gap: nothing records the task requests | f11-peer-and-control-protocols/42 |
| R52 | unmeasured | gap: nothing records `claude_authenticate` and its callback; Ryuzi's Claude sign-in is its own (ADR 0014) | f11-peer-and-control-protocols/43 |
| R54 | unmeasured | gap: nothing records the entrypoint and SDK identification in the request headers or the two opt-in variables | f11-peer-and-control-protocols/44 |
