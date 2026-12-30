# Largest source files, split seams and a short test command

Clone docs-arch, main 53dd4a4c. Counts from `find apps/cli/src crates/ryuzi-engine/src -name '*.rs' -not -path '*/tests/*' | xargs wc -l`. Test lines run from the `mod tests` line to end of file.

## 25 largest (lines; test lines)
tools.rs 14501 (8822, :5680); tui/tests.rs 13851 (all); tui/conversation.rs 10486 (963, :9524, plus test-only `mod sign_in` :2491-3374); domain/permission.rs 7723 (4193, :3531); output/anthropic.rs 5202 (2644, :2559); tui/composer.rs 3934 (2093, :1842); chat/tests.rs 3898 (all); output/journal.rs 3707 (1405, :2303); openai/responses/tests.rs 3427 (all); tui.rs 3222 (0, `mod tests;` :3222); tui/terminal.rs 3177 (windows tests :779, about 2060); enrollment.rs 3030; view.rs 2849 (1283); mcp.rs 2843 (733); print.rs 2559 (452); hooks.rs 2535; mcp/http.rs 2484; antigravity.rs 2474; http.rs 2262; catalog.rs 2249; output/tools.rs 2152; cli.rs 2121; credentials.rs 1888; mcp/stdio.rs 1830; chat.rs 1747.

## Split seams of the 8 largest production files
- **tools.rs** (production 5679; already has tools/*.rs): spec table and refusal texts :49-230; Effects ports :228-845; Judgement and Reads :1112-1550; shell control :1786-2330; permission check, propose :2323-3050; per-tool run :3553-4415; run_with_hooks loop :4869-5679.
- **conversation.rs** (production 9523): usage and plan credits :199-480; Running and Call rows :484-1900; key handling :4572-5159; login, effort, model :5290-6048; submit and interruption :6048-6777; poll :6777-7305; panels and status :7493-7900; permission and diff rows :8086-8930.
- **permission.rs** (production 3529; submodules certain, operands, outside, wrappers :7-11): types :18-210; Places :289-468; Policy decide :636-1515; shell lexing :1685-2530; operand checks :2635-2840; hook paths :2839-3410; globs :3411-3529.
- **anthropic.rs** (production 2557): client and exchange :54-560; plan headers :563-670; thinking memory :673-760; request and wire messages :965-1290; subscription signing and body rewrite :1288-2010; stream parsing :2110-2557.
- **composer.rs** (production 1841): types :32-290; setup :356-575; keys and history :576-870; list and mention completion :866-1215; enter, run, menu :1213-1500; hints, paste :1481-1630; editor helpers :1659-1840.
- **journal.rs** (production 2302): paths and listing :54-250; Projects Store :185-510; Writer :604-1290; Journal impl and rewind :1293-1460; owner lock :1462-1550; decode :1549-1760; encode :1784-1985; record_from, checksum, blocks :1985-2302.
- **tui.rs** (3222, no inline tests): run and boot :112-545; session() :543-911; dialogs and ask :1096-1480; Shell impl :1586-3222.
- **terminal.rs** (3177): console reading :33-630; windows mode :710-2840; non-windows mode and reader :2840-3177.

## Tests pinning them
- Unit lane, in-crate: `application::tools::tests`, `domain::permission::tests`, `anthropic::tests`, `journal::tests`, `composer::tests`, `conversation::tests` and `sign_in`, `tui/tests.rs` (442 fns) with `tui/tests/*`, `chat/tests.rs`.
- Print path: print.rs, tool_loop.rs (tool loop and permissions, header line 1), sessions.rs (journal, line 1), stream_json.rs, print_interrupt.rs, context.rs, mcp_http.rs, provider_accounts.rs.
- Terminal tests: 26 `terminal_*` targets, all `#[ignore]`, Windows pseudo console (terminal_shell.rs:7,34). Only terminal_discovery (2), terminal_questions (2) and terminal_shell (1) run without `--include-ignored` (g43-integration.log, 0.17 s).

## Gate timings (g43-*.log stamps)
fmt 6.5 s; clippy 21 s; unit 1.6 min (06:31:26-06:33:00; tests 26 s, 1439 tests); integration 15.8 min: stream_json 412 s, tool_loop 179 s, cli_root 175 s, print 97 s, mcp_http 24 s, rest under 5 s each; terminal 106.7 min (06:48:54-08:35:33): default_renderer 1541 s, sessions 921 s, discovery 591 s, shell 534 s, plan 386 s; fast: help 10.5 s, hooks 5 s, plugins 7.8 s, plugin_panel 22 s, walkthrough 18 s.

## Proposed command, about 6 minutes (logged sum 324 s plus compile)
1. `cargo fmt --check` (7 s)
2. `cargo clippy --locked --all-targets -- -D warnings` (21 s)
3. `cargo test --locked --workspace --lib --bins` (94 s; shell in-crate tests)
4. `cargo test --locked --test print --test print_interrupt --test sessions --test context --test cli_auth --test cli_doctor --test cli_mcp --test cli_version --test mcp_http --test openai --test plugins --test provider_accounts` (about 140 s)
5. `cargo test --locked --test terminal_help --test terminal_hooks --test terminal_plugins --test terminal_plugin_panel --test terminal_walkthrough -- --include-ignored --test-threads=1` (63 s)

Left out: stream_json, tool_loop, cli_root (12.7 min) and 21 terminal targets. Caveat: one warm run; compile time may add 30-60 s.
