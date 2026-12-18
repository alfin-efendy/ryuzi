# Print mode: how a Session and a Turn are assembled today

Paths are relative to the clone (local main 53dd4a4c). Read-only; nothing was built or run.

## Where the pieces are put together (all in `apps/cli/src/main.rs`, arm `Invocation::Print`, lines 159-484)

- Settings: `settings::read_tool_settings` (main.rs:178-185), `print_settings`/`project_values` (861-879, defined 861; engine `settings.rs:688,821`), model sources `ModelSources` (229-235, `model_settings` engine `settings.rs:700`). Trust comes from `print_trust` (177).
- Permission policy and Places: `print_actions` (main.rs:806-832) builds `Places::of_launch` and `Policy::new(launch, sources, trusted)` (engine `domain/permission.rs:438,652`) and passes them to `Actions::new` (engine `crates/ryuzi-engine/src/application/tools/judgement.rs`:489).
- Tools: the `Local` effects, `with_tool_search`, `with_timeouts` (main.rs:825-831), `with_web_search` (262), `with_skills` (304-310). `actions.offered()` (311) lists them. Engine `Actions` is `tools.rs:1555`.
- Tool servers: `plugins::mcp_servers`, `peers::saved`, `mcp::project_servers` (266-287), then `mcp::Client::start` and `actions.with_mcp` (293-303; engine `mcp.rs:794`). Trust gates which scopes start.
- Hooks: `hooks::Commands::for_print` (main.rs:200-201), boxed as `Box<dyn PromptHooks>` into `Configured` (457). Trait `PromptHooks` is engine `application/hooks.rs:292`.
- Provider access: Anthropic/OpenAI/Antigravity adapters (236-243, 332-334), `headless_chat` (main.rs:725-799) fills a `Memory` credential store, `Chat::new`, `login_all`. `chat.choose_headless` (406; engine `chat.rs:1391`), Combo via `select_combo` (397).
- Journal: `print::Launch::new` opens it early for `-c`/`--resume` (print.rs:707-746); otherwise `session::open` in `print::run` (818-826). `session.rs:60-130` is the CLI wrapper over engine `application/session.rs` (`Recorder` at 436, `Store`) and engine `journal/projects.rs` (`Projects`, `Entrypoint`).
- Agents: file agents `domain::agent::merged(agents::user(), agents::project())` (main.rs:324); `actions.enable_agents` in `print::run` (print.rs:832; `crates/ryuzi-engine/src/application/tools/agent.rs` (line 287)).
- Context: `instructions::session` (main.rs:313), `chat.set_context` (print.rs:871).

## Call path of one Turn (all in `apps/cli/src/adapters/input/print.rs`)

1. `main.rs:481` calls `print::run` (print.rs:773). It reads prompts (789), builds `Spending` (805), opens the Session (818), `set_up` (827), reopens history (836), binds the recorder (851-855).
2. `Configured::user_prompt` (127-201): runs SessionStart/UserPromptSubmit hooks via `hooks::check` (158; engine `hooks.rs:301`), then `submit` -> `Chat::submit_with` (chat.rs:1433) gives an `Outgoing`, and the prompt is journaled (`record_prompt`, 196).
3. `Configured::send` (222-609) is the loop. Each round calls engine `run_with_hooks` (print.rs:254; engine `crates/ryuzi-engine/src/application/tools/turn_loop.rs`:161). Its `send` closure (257-438) handles three request kinds: `Conversation`, `Isolated` (sub-agent), `WebFetch`, then enforces budget and max-turns and calls local `dispatch` (614).
4. `dispatch` (614-655) does the one-time fallback, then `Outgoing::continue_with` (chat.rs:615) -> `dispatch` in chat.rs:473 -> `Provider::stream`. Retries live in the adapters through `retry::send` (engine `retry.rs:24`; used at `anthropic.rs:226`, `openai.rs:130`, `antigravity.rs:188`). Waits are reported as `Event::Retry` and printed by `Notices` (print.rs:1161).
5. Tool calls: `run_with_hooks` decides each call (`crates/ryuzi-engine/src/application/tools/turn_loop.rs`:394-573). PreToolUse hooks come from the `before` closure (print.rs:454-480). Permission questions go to the `ask` closure, which in print mode is `|_, _| Answer::Unanswerable` (print.rs:439), so a needing-approval call is refused with `unanswered_text` (`crates/ryuzi-engine/src/application/tools/turn_loop.rs`:573). Results are journaled through the `record` closure (442-453).
6. After a reply with no tool call, Stop hooks run (print.rs:495-531); a block adds a reminder and loops (532-554), capped by `stop_block_cap`.
7. Interrupt: `Interrupt` (engine `retry.rs:96`) is made in main.rs:443, hooked to console events in `prepare` (454; engine `process.rs:124`), and passed into `Cancel::with_interrupt` (print.rs:441) and every send. `TurnError::Interrupted` prints `Execution error` (1035).
8. End: `chat.finish_with` or `chat.fail` (print.rs:564, 584; chat.rs:1636,1650), then `notification_turns` (1103) runs background-end Turns, then result output (991-1054). stream-json goes through `answer_records` (1314) and `Records::turn` (`print/records.rs`).

## Engine versus CLI

Already in `crates/ryuzi-engine`: `Chat`, `Outgoing`, retry and `Interrupt`, `Actions`, `run_with_hooks`, `Policy`/`Places`, `PromptHooks`/`hooks::check`, `Recorder`/`Store`, agents runner, `domain::turn`, and all of `adapters::output` (settings, mcp, hooks, journal, providers). `apps/cli/src/adapters.rs` just re-exports it as `output`.

Still in `apps/cli`: the assembly in `main.rs:159-484` (about 330 lines), `headless_chat`, `print_actions`, `Configured`/`Launch`, the whole Turn loop `Configured::send` (budget, max-turns, fallback, Stop-hook loop, sub-agent/WebFetch routing), `Spending` (`print/pricing.rs`), output formats and `Records`. The Stop-hook loop is written twice: print.rs:495-554 and `tui/tool_hooks.rs:214-260` (`run_turn`); the TUI also calls `run_with_hooks` (`tool_hooks.rs:237`).

Unverified: the TUI's own assembly was not mapped.
