---
id: mods/15
type: story
title: "A mod adds slash commands and hears those that run"
status: ready-for-agent
blocked_by: [09]
covers: [R17, R20, R23]
areas: [mods/commands]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: A mod adds slash commands and hears those that run

## Outcome

A command that a mod registers stands in the `/` menu from the next key on. It runs the mod's hook, in the shell and as the prompt of a print run. Demo path: run a mod that registers `/hello` and answers it, type `/hel`, choose it, and read its output. Then run `ryuzi --plugin-dir <folder> -p "/hello"`.

## Why

Both published mods open their panes with commands of their own. Spec: mods R23, R17 (`command.run`), R20 (`$.command.register`).

## Interfaces

Consumes (exists at this ticket's base):
- the chain of hooks, in which `next(e)` runs what is beneath (from 08)
- the skipping of a hook that fails, and its `.catch` handler (from 09)
- The list of commands, its menu, `/help`, and how the shell and a print run each run a command (existing).
Produces (exact, because 22, 34 and 43 build on it):
- `$.command.register(command)` resolves to `{ command, dispose }`
- the event `command.run` for every slash command, built-in ones included, with its `origin` and `presentation`

## Acceptance criteria

- [ ] AC1 Given `$.command.register` in `register` or later, then the command stands in the `/` menu and in `/help` from the next key on, with its description and argument hint. With `isHidden` it stands in neither and runs when it is typed in full. `dispose()` takes it out. Verify: a test at AS2 for each.
- [ ] AC2 Given a `command.run` hook that answers `{ text }`, then the text is the command's output in the transcript and no request leaves. `context` reaches the Model with the next prompt and is not shown, and with `isTextDisplayOnly` the text is in no request. Verify: a test at AS2 and one at AS3 that reads the next request.
- [ ] AC3 Given a built-in command, a skill and a command file, then a hook hears each with `command` and `args`, and may change `args` before it runs. Verify: a test at AS5 for the three.
- [ ] AC4 Given the prompt `/hello` in a print run, then the run prints the command's text and ends, with `exitCode` as its exit status when that is given. `presentation` is `{ isFullscreen: false, columns: 80 }` without a terminal. A command with `isTerminalOnly` is not offered there. Verify: a test at AS1 for the three formats.
- [ ] AC5 Given a command that no hook answers, then its output says so in Ryuzi's words. Verify: a test at AS2 and one at AS1.
- [ ] AC6 Given the name or an alias of a built-in command or of another mod's command, a name with a space, or nine aliases, then the call rejects and its message names the member and the reason. The mod's own name again replaces the command. Verify: a test at AS5 for each.
- [ ] AC7 Given `immediate: true` and a running Turn, then the command runs at once. Without it, it waits for the Turn's end. Verify: a test at AS2 for both.

## Test seam

AS2 of the root spec for the menu and the output, AS1 for a print run, AS3 for what the Model reads, and AS5 for the event.

## Edge cases to pin

- An alias that is typed reaches the hook as the command's `name`.
- A mod that is switched off takes its commands with it.
- A command's hook that runs long can be ended with Escape, and the prompt stays usable.

## Scope

Owns: mods/commands.
Touches shared: the list of commands, and the two places that run one (the shell and a print run).
Out of scope: `$.command.list` and `$.command.run`, which are missing parts.

## Hints (may be stale)

- `crates/ryuzi-engine/src/domain/command.rs` holds the built-in table. `composer/enter_run_menu.rs` of the shell and `command()` in `print.rs` run commands apart from each other. `refresh_skills` changes the list while the shell runs.

## Open questions

None.
