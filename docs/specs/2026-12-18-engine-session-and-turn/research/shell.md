# How the interactive shell builds a Session and drives a Turn

Paths are under `apps/cli/src/` unless a crate is named; the engine is `crates/ryuzi-engine/src/application/`. Checked at local main 53dd4a4c.

## 1. Assembly: two hand-written copies

- Print assembles inline in `main.rs:159-484` (settings, plugins, hooks, MCP, context, Chat, Configured) and hands the pieces to `print::run` (`adapters/input/print.rs:773`). The shell assembles in `tui.rs::session` (`tui.rs:543-907`) and `main.rs:109-155`. Nothing builds a Session once for both.
- Same engine pieces, built twice: Actions (`main.rs:806-832` vs `tui.rs:360-390`), Policy/Places (`Places::of_launch` in both), context (`instructions::session("print", ...)` `main.rs:313` vs `("interactive", ...)` `tui.rs:799`), `enable_agents` (`print.rs:832` vs `tui.rs:809`), `set_task_tools`/`set_plan_profile`/`reopen_tools` (`print.rs:833-835` vs `conversation.rs:4081, 4248-4249`), hooks (`Commands::for_print` `main.rs:200` vs `for_shell` `tui.rs:833`; the same `Commands::read`, `hooks.rs:269-300`).
- Where the shell calls print's code: no call into `print.rs`. The shared code is the engine (`run_with_hooks`, `hooks::*`, `Chat`) plus `adapters/input/session.rs` (`try_open_in`, `Opener::Shell|Print`, `tui.rs:2078`) and `selection.rs`. "Through print mode's code" in commits 1e7048d0, 6f4d92c5, d3d7e1b4 means engine code or a copied loop.

## 2. The Turn

- `conversation.rs:9146 start()` spawns one thread per Turn, which locks `SharedActions` for the whole Turn (`9268`) and calls `tool_hooks::run_turn` (`tool_hooks.rs:217`). That is a copy of print's `send` loop (`print.rs:222-609`): both wrap `tools::run_with_hooks` (`crates/ryuzi-engine/src/application/tools/turn_loop.rs`:161) in the Stop-hook retry loop (`tool_hooks.rs:236-289` vs `print.rs:252-555`).
- Events go over an mpsc channel to the UI thread (`Event::Delta/Ask/Collect/Plan/Answered/TakePrompts`, `conversation.rs:6900-7010`). Print draws nothing and records straight to the journal (`print.rs:442-453`).
- Stop: `stop_turn` (`conversation.rs:6347`) sets the Interrupt and cancels. Print uses Ctrl+C events (`main.rs:454`).

## 3. How questions reach the screen

`run_with_hooks` takes an `ask` callback returning `Answer` (`crates/ryuzi-engine/src/application/tools/effects.rs`:531) for three kinds, `Inquiry::Permission/Collect/Plan` (`crates/ryuzi-engine/src/application/tools/effects.rs`:431).
- Print passes `|_, _| Answer::Unanswerable` (`print.rs:439`): denial text, no screen.
- The shell's callback sends `Event::Ask/Collect/Plan` and blocks on `answer.recv()` (`conversation.rs:9311-9330`); the UI opens `Panel::Permission/Collect/Plan` (`6932-6985`).
- Sub-agents: `agent.rs:700-705` asks only `if interactive`.
- Sign-in has no engine seam. `/connect` runs `enrollment::interactive_login` on its own thread (`conversation.rs:5687`), with `SignInUpdate` messages (`2731`). Print only loads saved credentials (`main.rs:725-770`); the shell calls `chat.login_all()` (`tui.rs:732`).

## 4. What `interactive` controls

Set only by `Actions::interactive()` (`crates/ryuzi-engine/src/application/tools/shell_control.rs`:102), called at `tui.rs:389`. In the engine it:
- offers AskUserQuestion, EnterPlanMode and ExitPlanMode, and hides Monitor (`crates/ryuzi-engine/src/application/tools/judgement.rs`:299-330, `crates/ryuzi-engine/src/application/tools/permission_check.rs`:695-698);
- turns Verdict::Ask into a real question (`crates/ryuzi-engine/src/application/tools/permission_check.rs`:641-649, `hooks.rs:82`);
- words background starts differently (`bash.rs:319`);
- stops taking up background ends within the Turn (`crates/ryuzi-engine/src/application/tools/shell_control.rs`:421, 481);
- lets the Turn pull queued prompts (`crates/ryuzi-engine/src/application/tools/turn_loop.rs`:922);
- swaps the sub-agent inventory (`agent.rs:640-641`).

## 5. Drift (behaviour differences found)

1. Plugin MCP servers: print starts them (`main.rs:267`, `295`); the shell never does (`tui.rs:863` passes only saved, project and command-line servers; no `plugins::mcp_servers` in `tui*`).
2. Plugin agents: the shell adds `loaded.agents()` (`tui.rs:768`); print's agent list is user and project files only (`main.rs:324-325`; no `.agents()` call in print).
3. MCP token counting: print counts saved MCP results (`print.rs:262-264`, `count_mcp_result` `chat.rs:504`); the shell drops it (`TurnRequest::Conversation(wire, ..)`, `conversation.rs:9283`).
4. Saved mode: print records the prompt with `None` (`print.rs:1425`), the shell with `Some(mode)` (`conversation.rs:9183`).
5. Reopen: print `reopen_headless` refuses a Provider change (`chat.rs:1668`); the shell uses `restore_journal` (`1587`) plus a Transfer dialog (`tui.rs:842`).
6. Options only print honours: `--betas` (`main.rs:239`), `--fallback-model` (`print.rs:614`), max turns, budget, system-prompt options and `--add-dir` (`main.rs:166, 313`; the shell passes `SystemOptions::default()`, `&[]`, `max_turns` None).
7. Local effects: `Local::new(.., true)` in print, `false` in the shell (`main.rs:825`, `tui.rs:376`); only print can discard outputs on exit.
8. Hook details: print builds PostToolUse progress (`print.rs:476-478`); the shell's `before` returns the verdict only (`tool_hooks.rs:177`).
9. Likely latent: `Chat::offer` snapshots `mcp_needs_auth` (`chat.rs:754-760`). Print calls it after MCP start (`main.rs:385`), whose context then says "This Session is not interactive" (`chat.rs:817`). The shell calls it once before MCP starts (`conversation.rs:4247`), so the Model is never told. This is by code reading only, not run.
