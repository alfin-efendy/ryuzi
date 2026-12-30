# Verification: F11 Peer and control protocols

The second agent's check of the draft (R10 of the docs-restructure-parity-audit spec), on 2026-12-18. The agent started with a fresh context. It read this folder, the reference (the `modules/` folder of the reference build 2.1.337, searched, never run) and the code of the repository before it read the first implementer's report. Before the check it merged the integration tip, which holds the amended root spec (D45, D46) and the approved specs of F01 to F09.

## Method

- Every reference evidence quote of `spec.md` and `research/surface.md` (326 in the draft, 327 after the fixes) was searched as fixed text in the chunk it names, and its length was checked against the 15-word limit.
- Every proof of `ledger.md` was looked up. Each `apps/cli/tests/<file>.rs::<function>` and `src/<file>::<function>` was found as a `fn` in that file, and each fixture path as a file under `tests/fixtures/`. All of them exist.
- The cited tests of the rows below were read to see whether they compare the fixture or the behaviour the row names. Every fixture of `tests/fixtures/protocols/` was searched for in `apps/cli/tests/` and `apps/cli/src/` and `crates/ryuzi-engine/src/`: 15 of the 49 are compared by no test, as the Current state section says.
- The control-subtype commands of the root spec were rerun. They return 111 names, then 177 names, of which 90 remain after the 87 message-subtype names are removed. The union is 127 names, and it equals the surface list's control subtypes without `success`. The env-var commands were rerun too: 1547 distinct names, 86 of which hold `MCP`, `SDK`, `ENTRYPOINT` or `XAA`. Each of the 86 is either a surface row or named under "Not reached", with the four `CLOUDSDK_*` names counted as one group.
- The surface lists of all fifteen families were compared item by item. F01 to F09 came from the integration tip. F10 and F12 to F15 came from their draft branches, rewrite-specs--16 and rewrite-specs--18 to rewrite-specs--21 under the docs prefix, read with `git show`.
- The first implementer's concerns were checked first: the boundary items, the env-var reading and the two `.requiredOption(` registrations.

## Rows checked

26 requirement rows, five decisions and the surface list.

| Row | Checked against | Result |
|---|---|---|
| R1 | `chunk-ht86dyvc.js`. `apps/cli/tests/common/mcp.rs::allowed` replays `tests/fixtures/protocols/mcp-client-lifecycle-print.json`. `inline`, `several` and `invalid_config_options` assert the refusals | matches |
| R2 | `apps/cli/tests/print/mcp_scopes.rs::strict_starts_the_command_lines_servers_only` replays case `sc-strict`, and the second test checks that no saved server starts | matches |
| R3 | `mcp_scopes.rs` replays `sc-order` and `sc-same-local-project`. `terminal_mcp.rs::scope_servers_start_at_launch_without_dialog_replay_recordings` replays `ms-user-120x40` and `ms-local-120x40` (pseudo-console lane) | matches |
| R4 | `chunk-w5hzhzjk.js`. `terminal_mcp.rs::project_mcp_two_new_servers_rejected_replays_recording` says itself that it does not compare the recorded rows, and the ledger's gap names that difference | matches |
| R5 | `mcp_scopes.rs::an_untrusted_workspace_starts_user_and_local_servers_and_withholds_the_projects` compares case `sc-untrusted` and the notice | matches |
| R6 | `apps/cli/tests/common/mcp.rs::early_exit_closes_peer` checks the server's environment, and `terminal_mcp.rs::mcp_exit_closes_peer` checks `eof` at exit. `mcp-client-faults-print.json` is used by no test, as the gap says | matches |
| R7 | `apps/cli/tests/mcp_http.rs`: `status_500` (fault case 2), `malformed` (case 4), `expired_session_replays_the_refused_call_once` (case 1), `other_404s_do_not_repeat_the_call`. In `crates/ryuzi-engine/src/adapters/output/mcp.rs`, only `type` `http` reaches the HTTP parser | mismatch 2 |
| R10 | `mcp_http.rs::expansion` and `fixed_authorization` replay cases 0 and 1 of `mcp-http-headers-and-helper-print.json`. `crates/ryuzi-engine/src/adapters/output/mcp/http.rs` refuses every field except `type`, `url`, `headers` and `timeout` | matches |
| R11 | `crates/ryuzi-engine/src/adapters/output/mcp/http.rs` connects through `Persistent::connect`, which never calls `proxy_for`. The three proxy fixtures are used by no test | matches |
| R12 | `mcp_http.rs::timeout_cancels_in_the_same_session` (fault case 6). `apps/cli/src/` and `crates/ryuzi-engine/src/` reads none of the `MCP_*` timeout variables | matches |
| R13 | `apps/cli/tests/common/mcp.rs::list_changed_over_stdio` and the two `mcp_http.rs` list-change tests | matches |
| R17 | `apps/cli/tests/common/mcp.rs::collision_on_stderr` asserts Ryuzi's refusal text. `apps/cli/src/` and `crates/ryuzi-engine/src/` does not read `CLAUDE_CODE_MAX_MCP_DESCRIPTION_LENGTH` | matches |
| R18 | `terminal_mcp.rs::mcp_escape` covers Escape at the permission question, not during a slow call. `mcp-slow-call-escape-120x40.json` is used by no test | matches (state `measured` is right) |
| R20 | `chunk-706v46py.js`: the tool is added only when `CLAUDE_CODE_ENABLE_REFRESH_MCP_TOOLS` is set | matches |
| R24 | `chunk-zm2xkyd6.js`: "XAA is not enabled (set CLAUDE_CODE_ENABLE_XAA=1)". The switch is a local variable | matches |
| R25 | `apps/cli/src/adapters/input/cli/mcp.rs` and the two `apps/cli/tests/cli_mcp.rs` tests | mismatch 3 |
| R27 | `apps/cli/tests/cli_mcp.rs` compares the add and remove steps of `mcp-cli-add-list-get-remove.json`. `apps/cli/src/adapters/input/cli/hidden.rs` knows `list` and `get` only as names | matches |
| R28 | `apps/cli/src/adapters/input/cli/mcp.rs`: `remove` takes only a bare name, so `-s` is refused | matches |
| R31 | `chunk-w5hzhzjk.js`, `disableDirectMcpSkills` stays here by the run's ruling | matches |
| R33 | `chunk-sfa19kb1.js`, `chunk-3j6a2jhb.js`, `chunk-6h26ckgb.js`, `chunk-48dbct1s.js`, `chunk-1fxgzmkf.js` | mismatch 4 |
| R39 | `chunk-reem340j.js` reads `CLAUDE_AGENT_SDK_DISABLE_MCP_MANIFESTS` and `DEBUG_CLAUDE_AGENT_SDK`. `ALLOW_ANT_COMPUTER_USE_MCP` has no reader outside the registry | mismatch 5 |
| R40 | `tests/fixtures/protocols/stream-json-control-requests.json`: its cases and its `coverage` text | mismatch 6 |
| R41 | The fixture's `initializeResponse` and the register part's control requests row | matches |
| R42 | The fixture's cases "interrupts idle and during a held stream" and "interrupt, then a second user message" | matches |
| R43 | The fixture's `can_use_tool` cases, the reply with an unknown `request_id` included | matches |
| R54 | `chunk-48dbct1s.js` puts `agent-sdk/` and `client-app/` into the user agent and maps `x-client-app` to `CLAUDE_AGENT_SDK_CLIENT_APP` | matches |
| D1, D2 | The rerun of the control-subtype commands (see Method) | matches |
| D6 | The gates of XAA, RefreshMcpTools and channels in the reference | mismatch 4 |
| D7 | The readers of the two SDK variables | mismatch 5 |
| D10 | The rerun of the env-var commands (see Method) | matches |
| Surface list | Every quote, and the counts of the Completeness section (34 options, 14 setting keys, 52 env vars, 5 tools, 7 input keys, 128 control subtypes) | mismatch 1 |

## Mismatches and fixes

1. **Four quotes were not verbatim.** The reference writes three of them with JavaScript template backticks, and the draft had changed those backticks to apostrophes: the `mcp__` prefix in R17 and in the surface row, and the `deniedMcpServers` and `managedMcpServers` rows. Fixed: each quote now ends before the backtick (`"mcp__${e}__${n}"` and `...describe("`).
2. **R7 missed two tests and a fixture.** The malformed answer and the other 404s are compared by `apps/cli/tests/mcp_http.rs::malformed` and `apps/cli/tests/mcp_http.rs::other_404s_do_not_repeat_the_call`, but the ledger did not cite them. `tests/fixtures/protocols/mcp-http-stateless-tool-print.json` belongs to R7, and no test compares it. Fixed: both tests are added to R7's proof, and the fixture is named in R7's gap.
3. **R25's gap was incomplete.** `apps/cli/src/adapters/input/cli/mcp.rs` accepts `--transport` only with `http` or `sse`. It does not accept `-t` or `--transport stdio`, and it reads the options only in one fixed order before the name. Fixed: R25's gap names these.
4. **Channels sit behind a vendor flag that defaults off.** The reference skips every channel server unless three things hold: the Provider is the vendor's own, the flag `tengu_harbor` is on (it defaults off, `chunk-3j6a2jhb.js`), and the organisation policy `allow_channels` that the vendor's service sends allows it (`chunk-sfa19kb1.js`, `chunk-6h26ckgb.js`). `--channels` only names the servers. The flag service's environment override `CLAUDE_INTERNAL_FC_OVERRIDES` has a reader in `chunk-48dbct1s.js` that no module calls. Fixed under the run's vendor-flag rule, as F06 did for its R31:
   - R33 is `Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D46)`, with the flag's quote added to its evidence;
   - its ledger row is removed;
   - D6 no longer names channels, and the new D12 records the call.

   `allowedChannelPlugins`, `channelsEnabled`, `--channels`, `--dangerously-load-development-channels` and `channel_enable` keep R33 as their owning row, so F11 still lists `allowedChannelPlugins`.
5. **D7's reason was wrong.** The draft said that `CLAUDE_AGENT_SDK_DISABLE_MCP_MANIFESTS` and `DEBUG_CLAUDE_AGENT_SDK` have no reader outside the registry. Both are read in `chunk-reem340j.js`, which is the Agent SDK's client code (it spawns the CLI and sends `claude_authenticate`). They change the client's process, not the CLI. Fixed: D7 and R39 say so. The scope is unchanged.
6. **R40 claimed more than the fixture records.** The fixture's `coverage` says that `control_cancel_request` and malformed stdin lines are not covered. The Behaviour section said that a malformed line is "reported as recorded". Fixed: R40's gap names both items as not measured, and the Behaviour line says what the fixture records and what it does not.

`spec.mjs check` reports 0 errors and 0 warnings after the fixes.

## The first implementer's concerns

- **`.requiredOption(` registrations.** `mcp xaa setup --issuer` and `--client-id` are registered in `chunk-4nc4k4gj.js` with `.requiredOption(`, and both quotes are verbatim. Keeping them is right. The root spec's option search does not return them, so the root spec's count leaves them out. That is a finding for the root spec, not for this family.
- **Env-var reading.** The four-word reading of D10 was rerun and accounts for all 86 names. Names without one of the four words were not read one by one. The surface list says so under "Not reached".

## Boundary items

These are the items that F11's behaviour touches and that F11 leaves to another family. "Listed" means that the family's surface list on the integration tip or on its draft branch holds the item.

| Item | Kind | Owner | Listed |
|---|---|---|---|
| `--permission-prompt-tool` | option | F08 | yes |
| `--mcp-config` and `--strict-mcp-config` of the agent view's dispatched sessions (`chunk-sk23fbq3.js`) | option | F12 | not as separate items. The root options are F11's R1 and R2 |
| `/mcp__` (a server's prompts as commands) | slash-command | F03 | yes |
| `Elicitation`, `ElicitationResult` | hook-event | F10 | yes |
| `channels` (plugin descriptor member) | setting-key | F10 | yes |
| `mcpServers` (plugin descriptor member) | setting-key | F10 by this spec. F10's draft leaves it to F11, so the two drafts disagree | no |
| `allowManagedMcpServersOnly` | setting-key | F09 (f09/R30) | yes |
| `allowClaudeInChromeWithManagedMcp`, `remoteTools` | setting-key | F14 | yes |
| `McpTaskCheck`, `McpTaskResumePolling`, `McpTaskShowQuestion` (background MCP task tools) | tool | F12 | yes |
| `ListConnectors`, `SearchMcpRegistry`, `SuggestConnectors` (connector directory tools) | tool | F14 | yes |
| `DEBUG_SDK` | env-var | F01 | yes |
| `CLAUDE_CODE_SDK_HAS_HOST_AUTH_REFRESH`, `CLAUDE_CODE_SDK_HAS_OAUTH_REFRESH`, the four `CLOUDSDK_*` names | env-var | F04 | yes |
| `CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING`, `CLAUDE_CODE_WEBFETCH_MCP_TOOL` | env-var | F08 | yes |
| `CLAUDE_CODE_PLUGIN_MCPB_DIR`, `CLAUDE_CODE_PLUGIN_REMOTE_MCP_REACHABLE_HOSTS_HINT`, `CLAUDE_CODE_SKIP_PLUGIN_LOCAL_MCP_SERVERS`, `CLAUDE_CODE_SKIP_PLUGIN_MCP_BUNDLES`, `CLAUDE_CODE_SKIP_PLUGIN_MCP_SERVERS`, `CLAUDE_CODE_SKIP_PLUGIN_MCP_SERVERS_EXCEPT`, `CLAUDE_CODE_SYNC_PLUGINS_MCP_TIMEOUT_MS` | env-var | F10 | yes |
| `CLAUDE_CODE_DISABLE_MCP_TASKS`, `CLAUDE_CODE_DISABLE_MCP_TASK_BACKGROUND`, `CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS`, `CLAUDE_BG_DISPATCH_ENTRYPOINT` | env-var | F12 | yes |
| `CLAUDE_AGENT_SDK_DISABLE_BUILTIN_AGENTS` | env-var | F12 | no |
| `CLAUDE_CODE_BRIDGE_MCP_CARRIER`, `CLAUDE_CODE_BRIDGE_CHILD_CLI_ENTRYPOINT`, `CLAUDE_CODE_BRIDGE_CHILD_PROJECTS_ENTRYPOINT`, `CLAUDE_CODE_CHROME_LATE_MCP_SERVER`, `CLAUDE_CODE_CHROME_MCP_ORG_DENIED`, `CLAUDE_CODE_REMOTE_MCP_CONFIG`, `CLAUDE_CODE_REMOTE_SDK_URL`, `CLAUDE_CODE_REMOTE_TOOLS_MCP_ONLY` | env-var | F14 | yes |
| `CLAUDE_CODE_HOST_GUARDS_ARTIFACTS_MCP`, `CLAUDE_CODE_SDK_HAS_SESSIONS_OAUTH_REFRESH`, `CLAUDE_CODE_SPARE_DEFER_ALL_MCP` | env-var | F14 | no |
| The server types `sse-ide` and `ws-ide` | not an item | F13 | not applicable |
| The stream-json records that F11's behaviour writes (`system/init`'s `mcp_servers`, `system/elicitation_complete` and others) | message-subtype | F01 | yes |

The orchestrator compares all fifteen lists after ticket 21 merges. These five items are in no list:
- `mcpServers`, which each of F10 and F11 leaves to the other;
- `CLAUDE_AGENT_SDK_DISABLE_BUILTIN_AGENTS`;
- `CLAUDE_CODE_HOST_GUARDS_ARTIFACTS_MCP`;
- `CLAUDE_CODE_SDK_HAS_SESSIONS_OAUTH_REFRESH`;
- `CLAUDE_CODE_SPARE_DEFER_ALL_MCP`.

Of the 45 items in two lists (`run/surface-duplicates.tsv`), two touch F11: `allowedChannelPlugins` and `disableDirectMcpSkills`. F11 keeps both, and F10 is to drop them. Every other F11 item is in no other family's list.
