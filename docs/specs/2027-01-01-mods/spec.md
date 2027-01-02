---
title: "Mods: existing mods of Claude Code run in Ryuzi"
spec_id: mods
status: approved
size: standard
created: 2027-01-01
approved: "2027-01-02 by alfin-efendy"
approved_digest: "sha256:62878d4f5680b2e3c6a03a29334e43cf04f614d0d0acb4fdb6c4dc8a7d9c7637"
language: id
published: []
tickets: "docs/specs/2027-01-01-mods/tickets/"
tracker: local
tracker_epic: ""
---

# Mods: existing mods of Claude Code run in Ryuzi

## Summary

A mod is a plugin's own JavaScript or TypeScript that runs inside the program. It hears what happens in a Session, may change it, and draws panels on the screen. Ryuzi loads plugins today and ignores their mods without a word. After this spec, a mod that somebody wrote for Claude Code 2.1.358 runs unchanged in Ryuzi, with its panels, as long as it uses the parts listed here. Those parts are what the two published mods with terminal panels use, `claude-security` and `code-modernization`. This is the first of three specs. The second lets the Model write mods, and the third brings the rest of the interface.

## Intent and success

The owner decided on 2027-01-01 that mods get a spec now and do not wait for the first release. He answered "setuju" to this aim: plugins that others made for Claude Code run fully in Ryuzi, panels included. The two published mods are to appear and work as they do there.

- **SC1** `claude-security` 0.13.1, installed from its public marketplace without a change, shows its live map while a scan runs. On a screen of 160 by 40 the map stands beside the transcript. On one of 100 by 40 it stands above the prompt after `/claude-security-view`. The mod's buttons close the pane and bring it back.
- **SC2** `code-modernization` 1.2.0, installed the same way, opens its `Modernization` pane on a screen of 160 by 40 in a Workspace with an `analysis/` folder. `/modernize-panel`, `/modernize-review-pane` and `/modernize-sign` do what the plugin's `hooks/README.md` says, and a Read of an analysed file carries the mod's context to the Model.
- **SC3** Every member, event field, answer and element prop of [contracts/mods.d.ts](contracts/mods.d.ts) is used by at least one of Ryuzi's own test mods, and the test observes its effect. Where the contract says that a part has no effect or is never raised, the test observes that the mod runs on with it.
- **SC4** A Session without a mod starts no JavaScript engine and no thread for mods.
- **SC5** While one mod runs an endless loop, a typed letter still appears within 100 ms, and the pane of another mod goes on. After 5 seconds one dim line says that the looping mod was switched off.

## Goals, non-goals, anti-goals

- Goal: a published mod runs as it is, without a file added or changed for Ryuzi.
- Goal: a mod that fails costs the Session that mod and nothing else.
- Non-goal: a mod as a security boundary. A mod reads and writes files as the user does.
- Non-goal: every part of the reference's interface. What is missing is named to the user (R11).
- Anti-goal: a screen that waits for a mod.
- Anti-goal: cost for a user who has no mod: no thread, no engine, no delay.
- Anti-goal: a mod that silently does less than its author wrote. Ryuzi says what it lacks.

## Requirements

### From a plugin's folder to the Session

- **R1** Ryuzi runs the mod of every plugin that it loads: an installed plugin that is switched on, and one named by `--plugin-dir`. The mod is the one file that `modules` in the plugin's `hooks/hooks.json` names. This holds in the shell, in `-p` and with `--output-format stream-json`. Sub-agents use the mods of their Session.
  - Given two plugins with the same name, when a Session starts, then the mod of the one that loads first runs, and the other does not.
- **R2** A mod may be written in TypeScript, TSX, JSX or JavaScript. Its files end in `.ts`, `.tsx`, `.jsx`, `.js`, `.mjs`, `.cjs`, `.mts` or `.cts`, and each is an ES module. It may import files of its own plugin by relative path, and `claude-code`. Nothing else can be imported.
- **R3** Ryuzi awaits the module's `register(on, options)` and then raises `session.start` for it. `options` holds the plugin's `userConfig` values: the defaults of `plugin.json`, then what the user set.
  - What the user set is read from the user's settings, `--settings` and managed settings. The settings of a Workspace cannot set an option.
  - An option with neither a default nor a value is an empty text. A text that is not one of the option's declared `options` counts as not set.
  - When a required option has no value, or a value does not fit the option's type or bounds, the mod does not load, and the reason names the option.
- **R4** A Session whose plugins have no mod starts no engine and no thread for mods, and loads no library for them.
- **R5** The shell draws its first screen before it loads a mod. The first prompt is sent once every mod has loaded or failed and its `session.start` hooks have ended, at most 10 seconds after loading began. A mod that has not loaded by then counts as failed. A `session.start` hook that still runs goes on beside the Turn.
- **R6** One line warns the user when a plugin brings a mod: at its install, and at an update that brings a mod to a plugin that had none. `--plugin-dir` gives no such line.
- **R7** A mod does not load in these cases:
  - its plugin is switched off,
  - `--safe-mode` is set,
  - `--bare` is set and the plugin is an installed one,
  - `disableAllHooks` is `true` in the settings in force,
  - the Workspace is not trusted and enables the plugin itself.
- **R8** When a mod cannot be loaded, the other parts of its plugin load as before. The reason stands in the Errors tab of `/plugin`, in `plugin_errors` of `system/init` and in the debug log. No notice interrupts the start.
- **R9** `/reload-plugins`, and a change to the plugin in `/plugin`, start a mod anew when its files or its options changed, or when Ryuzi had switched it off. What the mod keeps in `$.state` and `$.store` stays, and its variables and timers do not. Its panes stay open and show their last tree until the new files draw. When the new files do not load, the panes close. A new start raises no `session.end`, and `session.start` follows. Switching a plugin off or uninstalling it raises `session.end` with the reason `unload` for its mod, closes its panes and removes its commands.
- **R10** At the end of a Session every mod hears `session.end`. All mods together get 1.5 seconds, and then the program ends whether or not they are done.
- **R11** A mod that uses a part that Ryuzi does not have still runs.
  - A call to a missing member of `$` throws a `TypeError` whose message names the member, for example `$.model.complete`.
  - A missing event never comes.
  - A missing element makes the tree that holds it invalid (R31).
  - The output of the install, and the Errors tab of `/plugin`, list the missing parts that the mod's files name. `plugin_errors` does not list them, because the plugin did load.

### Hooks and their bounds

- **R12** Hooks on one event form a chain. The mod of the plugin that loads first stands outermost, and within one mod the hook added first does. A hook may pass `e` on with `next(e)`, pass a changed `e`, change the answer that comes back, or answer without calling `next`. Beneath all mods stands what Ryuzi does today.
- **R13** A hook that throws, answers with a wrong shape or uses up its time is skipped, and the chain goes on without it. Its `.catch` handler answers in its place when there is one. The mod keeps running, and the debug log names the plugin, the event and the reason. When the hook had already called `next`, the answer of that call stands, and nothing runs twice.
  - Given a `tool.call` hook without `.catch` that refuses a command, when it throws before it answers, then the command runs as it does without the mod.
  - Given the same hook with a `.catch` that returns `{ deny }`, then the command is refused.
- **R14** Each mod has one QuickJS runtime and one thread of its own. While one of its hooks waits for `next` or for a call, the mod serves other events, so that a hook can stand around 16 tool calls at once. Mods do not see each other's variables. An idle mod uses no processor time.
- **R15** Ryuzi switches a mod off for the rest of the Session when it runs 5 seconds without giving way, or when its memory passes 128 MiB. Its hooks are skipped, its panes, band and commands go, and one dim line in the transcript says so with the reason. `/reload-plugins` starts it again.
- **R16** A mod finds the globals of the contract and no others. `eval`, `Function` with a string, `fetch`, `process`, `require`, `Intl` and `WebAssembly` are not there. `toLocaleString` of a number or a date works for `en-US` and gives what the reference gives.

### Events and calls

- **R17** Ryuzi raises the ten events of the table under "API contract", with the fields of the contract, at the moments that the table names.
- **R18** `tool.call`, `agent.spawn`, `turn.start` and `turn.complete` are raised for sub-agents and for the agents of a workflow too. They then carry `agentId`, and `agent.spawn` carries `workflow.runId` and `workflow.agentIndex` for a workflow's agent.
- **R19** Around a tool call the order is: the mods' `tool.call`, the PreToolUse commands, the permission rules and the question, the tool, the PostToolUse commands. So an input that a mod changed is checked as if the Model had sent it.
  - Given a deny rule for `Bash(rm *)` and a mod that changes `ls` into `rm x`, when the Model calls `ls`, then the rule refuses the call.
- **R20** `$` has the members of the contract, and they answer as it says, within the limits under "Constraints".
- **R21** A mod's own calls on `$` ask the user nothing, and the permission rules do not bind them.
- **R22** `$.session.version()` answers the release of Claude Code that Ryuzi follows, today `2.1.358`, and not Ryuzi's own version.
- **R23** A command that a mod registers is in the `/` menu and in `/help` from the next key on, and running it raises `command.run`. In a print run the same command works as the prompt. A command that no hook answers says so as its output.
- **R24** `$.prompt.submit` sends a prompt as the plugin. It waits until the Session is idle and then starts a Turn, and with `wait: false` it enters the running Turn. A print run ends only when such a waiting prompt has had its Turn. The transcript names the plugin. The Model reads a line that names the plugin before the text, unless `asUser` is set.
- **R25** `$.state.set` with `lasts: 'transcript'` keeps the value with the conversation. A resume or a fork brings it back, a rewind brings back what stood there, a compaction keeps it, and `/clear` starts without it. A value without `lasts` stays until the program ends, also over `/clear`.

### On the screen

- **R26** A pane that a mod opens stands in a column at the right of the transcript in fullscreen from 110 columns on. It stands above the prompt in the classic screen and on narrower ones. A pane that the user asked for appears at any width. Opened by the mod alone it appears from 144 columns, or from 110 once the user has opened that pane before. Otherwise `$.ui.open` answers `{ isPlaced: false }` with the reason, and the pane appears when the terminal is wide enough or the user opens it.
- **R27** Open panes share one place, and the changes of `/diff` are one of them. From two panes on, a row of tabs stands on top.
- **R28** Each mod that hooks the component `AbovePrompt` gets rows of its own directly above the prompt. The user can collapse this band and open it again.
- **R29** A mod may rewrite the hint line under the prompt, add text to its end, or draw its own line there.
- **R30** The screen never waits for a mod. It draws the last valid tree that the mod gave, and an empty frame before the first.
- **R31** Ryuzi draws the elements Box, Text, Button, Input, Code and Raster with the props of the contract. A tree that holds another element, a prop that the element does not take, or a child where none goes is invalid. Ryuzi then skips the hook that returned it (R13).
- **R32** The user reaches a pane, and a band that holds a Button or an Input, with `ctrl+x tab` or a click. Every key can be changed in `keybindings.json` as today. The keys there are:
  - Tab and Shift+Tab walk the buttons and fields, and in the band Right and Left do so too.
  - Enter presses, and in the band Space does so too.
  - Up, Down, PageUp, PageDown, Home and End scroll.
  - Escape returns to the prompt.
- **R33** Three things make Ryuzi draw a mod's place again, at most 30 times a second:
  - `$.ui.invalidate('ui.render')`,
  - a write to a `$.state` value that the place read while it was drawn,
  - a change of its props or its width.
- **R38** `$.ui.blit` puts new cells into a Raster without running a hook. Ryuzi takes up to 120 a second and shows at most 60.
- **R34** `$.ui.toast` shows a line for 4 seconds, `$.ui.status` keeps one line under the prompt, and `$.ui.log` adds a dim line to the transcript.
- **R35** With the screen reader on, a pane is plain text above the prompt: its title, its text line by line and its buttons by their labels, without a Raster. Ryuzi writes it when the pane opens and when the user goes into it, not at every redraw. The band is written in the same way, a toast and a log line once as a line of text, and a status and the hint line with the footer.

### Cost

- **R36** The release executable for Windows grows by at most 5 MB over the commit before the first ticket of this spec. On 2027-01-01 it had 42,522,624 bytes.
- **R37** A Raster of 72 by 18 cells makes a frame at most 2 ms longer. This is the median of 100 frames in a release build, with and without the Raster.

## Current state

- **Loading.** Ryuzi reads `hooks` from a plugin's `hooks/hooks.json` and ignores `modules` ([research/ryuzi-engine.md](research/ryuzi-engine.md)). Ticket f10/73, ready and not built, would report such a plugin in `plugin_errors`. Row R80 of the F10 spec says that a spec of its own follows, and this is that spec.
- **Hooks.** The engine has one seam, `PromptHooks`, for the commands of SessionStart, UserPromptSubmit, PreToolUse, PostToolUse, PostToolUseFailure and Stop. It is synchronous, and one lock is held for a whole run of hooks. It tells a hook what happens. It cannot wrap the step, and it cannot replace a tool's result.
- **JavaScript.** QuickJS is in the executable through `rquickjs` 0.15.0. Workflow scripts run in it behind a port of the engine ([ADR 0088](../../adr/0088-run-workflow-scripts-in-a-bounded-quickjs-context.md)), and highlight.js runs in it in the shell ([ADR 0085](../../adr/0085-run-highlight-js-in-quickjs.md)). A workflow's runtime ends with its script and has no module loader, so it cannot carry a mod.
- **Screen.** The shell computes rows by hand and has no general layout ([research/ryuzi-shell.md](research/ryuzi-shell.md)). The column of `/diff` has the widths, the keys and the mouse that a pane needs, but it is built for one content. The key contexts `AbovePrompt`, `AbovePromptInput`, `Pane` and `PaneField` exist with their default keys, and only the `/diff` column uses one of them. There is no toast.
- **Options.** Ryuzi does not read a plugin's `userConfig` yet. Ticket f10/29 keeps what the user sets.
- **Workflows.** Plugin workflows run, and the result of the Workflow tool carries the run's id, which `claude-security` reads.
- **The two mods.** `claude-security` has 2,704 lines of JavaScript, and `code-modernization` has 7,659 lines of TypeScript. Both loaded in a trial with QuickJS, and their `register` ran to its end. No hook was called in that trial ([research/measurements.md](research/measurements.md)).

## Constraints

- Names, fields and answers are those of Claude Code 2.1.358 ([ADR 0103](../../adr/0103-follow-2-1-358-and-read-the-code-of-2-1-337.md)). Every text that Ryuzi shows is its own (ADR 0025, ADR 0079).
- Mods come from Ryuzi's own folders and from `--plugin-dir`, never from another installation's profile.
- No file of the two published mods enters this repository. `claude-security` has a licence that does not allow it.
- JavaScript engines stay in output adapters ([ADR 0074](../../adr/0074-keep-one-executable-in-layers-with-dependencies-pointing-inward.md)). The test `only_the_adapter_names_the_engine` covers the new adapter too.
- New dependencies are Oxc 0.165.1 (parser, semantic, transformer, codegen) and taffy 0.17.0 (flexbox only), or later versions. `cargo deny` must pass with them.

| Limit | Value |
|---|---|
| One file of a mod; a mod with all its imports | 1 MiB; 8 MiB |
| Loading of all mods before the first prompt goes | 10 s |
| Own time of a hook; of its `.catch` | 40 s; 15 s |
| Time to stop after `next.signal` aborts | 5 s |
| One stretch without giving way | 5 s |
| Memory of one mod | 128 MiB |
| Waiting for calls on `$` within one `ui.render` hook; within one `tool.call` hook | 30 s; 20 minutes |
| `turn.start` of an agent holds its first request | 3 s |
| `session.end`, all mods together | 1.5 s |
| Matcher | 8 levels, 256 values, 64 KiB for one text |
| Tree of one place | 100,000 characters of text, and another 100,000 in the values of Inputs |
| Tree of one place, count and depth | 20,000 elements, 64 levels |
| A key, a path or another name in a tree | 10,000 characters |
| Raster | 1 to 512 columns, 1 to 256 rows |
| Pane id; title | 1 to 64 characters of `A-Z a-z 0-9 _ -`; 4,096 characters |
| The `value` of a pane that closes | 100,000 characters |
| `$.fs`, one read or write | 4 MiB |
| `$.store`, one plugin | 4 MiB of JSON |
| `$.state` | 100,000 characters a value, 256 values and 400,000 characters a plugin |
| `$.ui.log` | 2,000 characters drawn, 10,000 in the debug log |
| `$.ui.toast`, `$.ui.status` | 2,000 characters |
| Toasts | 50 on the screen, 50 waiting |
| Panes that Ryuzi remembers as opened by the user | 64 |
| Shortest time of `$.clock.every` | 1 ms |

A hook's own time does not count while it waits for `next` or for a call on `$`. Waiting for `$.clock.sleep` does count.

## Approaches considered

1. **QuickJS, one runtime and one thread for each mod, Oxc for TypeScript, taffy for layout (chosen).** It adds 3.7 MB to the executable. Each of the two mods holds under 1 MB of JavaScript memory. The live map of `claude-security` takes about 4.5 ms a picture at 72 by 18 and 9.4 ms at 90 by 40, in the mod's own thread.
2. QuickJS with one thread for all mods, as the reference has one worker. Rejected: an endless loop in one mod would stop them all.
3. V8 in the executable through `deno_core`. Rejected by the owner, who wants the program light. It adds 44.7 MB to a file of 42.5 MB. It drew the live map 1.9 to 3.8 times as fast, and it would have brought `Intl`.
4. V8 in a helper process, as Codex has it. Rejected with approach 3. It also adds a second process and a protocol between the two.
5. SWC in place of Oxc. Rejected: 8.7 MB against 3.5 MB, and half the speed on the same files.

The figures were measured on 2027-01-01 with small programs on one Windows PC, not in Ryuzi ([research/measurements.md](research/measurements.md)).

## Design

### User interface

Design system: none in this repository. Colours come from Ryuzi's themes. The sketches are [mockups/pane-and-band.txt](mockups/pane-and-band.txt), and the owner accepted them on 2027-01-02. He saw sketches 1 to 5. Sketches 6 to 9 were drawn afterwards from the text of this section, and show states that the first five lack. The rows that a mod draws are examples, and so are the words on its buttons. Only the frame, the tabs, the marks and the places are Ryuzi's. The sketches are 98 columns wide to fit a page, and a real column needs 110.

The classic screen has no mouse today, and this spec adds none. There the marks `✕` and `[-]` are drawn, and the keys do their work.

#### S1 Pane beside the transcript

Sketch 1. Regions, from the top:

1. The top row, with the close mark `✕` at the right.
2. The body, which is the mod's tree.

| Width | Value |
|---|---|
| Screen needed | 110 columns, in fullscreen |
| Default width | 45 % of the screen, at most 90 cells, and the transcript keeps 70 |
| Width that the mod asked for with `columns` | taken, within 24 cells and 45 %, and the transcript keeps 60 |
| Width that the user set | wins over both, within the same bounds. It is one width for all tabs and holds for the Session |
| `bodyColumns` | the cells inside the frame |

| State | When | What the user sees |
|---|---|---|
| Waiting | the mod has not drawn yet | the frame with an empty body |
| Shown | a valid tree is there | the tree, cut at the right edge |
| Longer than the room | the tree has more rows than the body | the body scrolls |
| Hook failed | the tree is invalid or the hook was skipped | the last valid tree, or an empty body |
| In use | the user went into the pane | the button or field with the focus is inverse |
| Gone | the mod was switched off | the pane closes, and the line of S5 stands in the transcript |

Keys: `ctrl+x tab` and a click go into the pane. Tab, Shift+Tab, Enter and Escape act as in R32. `ctrl+x` with an arrow makes the pane wider or narrower by 4 cells, and the border can be dragged. `ctrl+x x` and a click on `✕` close it. These are the keys of the `/diff` column today. Escape closes the pane only when the mod opened it with `closeOnEscape`.

A pane survives `/clear`. In the detailed transcript (`ctrl+o`) it is hidden, as the `/diff` column is.

#### S2 Several panes in one column

Sketch 2. The top row holds one tab for each pane, with the pane's title, in the order in which the panes were opened. The shown one is inverse and bold. Tabs that do not fit are counted at the end as `2 more`.

- A new pane becomes the shown one, unless the user is in another pane at that moment.
- When the changes of `/diff` open by themselves, as they do today after a file changed, they get a tab and the mod's pane stays the shown one.
- Opening a pane that is already open changes its title and size and shows nothing new.
- When the shown pane closes, the one that was opened last is shown.
- A click on a tab shows its pane. `ctrl+x tab` goes from the prompt into the shown pane and then to the next one. After the last pane comes the band, when it holds a Button or an Input, and then the prompt again.
- `/diff` opens and closes its tab with the title `Diff`, and prints `Diff panel shown` or `Diff panel hidden` as today. With `/diff` alone there is no row of tabs, and its column looks as it does today.

#### S3 Pane above the prompt

Sketch 3. The pane has a rounded border, with the close mark in the top line. It stands directly above the band, or above the prompt when there is no band. In the classic screen and below 110 columns every pane stands here.

- The height follows the tree. The least is 5 rows. The most is a third of the screen's rows in fullscreen. In the classic screen it is the larger of a third and the rows less 11.
- `rows` of the mod is a wish within these bounds. The height that the user set with `ctrl+x up` and `ctrl+x down` wins.
- States, keys and tabs are those of S1 and S2. The row of tabs stands inside the border.
- The `/diff` panel of the classic screen stays as it is and is not a tab.

#### S4 Band above the prompt

Sketches 4 and 5. Each mod that returns a tree for `AbovePrompt` has its rows here, in the order in which the plugins load. `[-]` stands at the right of the first row.

| State | When | What the user sees |
|---|---|---|
| Absent | no mod returns a tree | nothing, and no row is taken |
| Shown | at least one tree | the rows and `[-]` |
| Too tall | more rows than the band may take | the band scrolls, with `3 more` as its last row |
| Collapsed | `ctrl+x ctrl+a`, or a click on `[-]` | `▸ plugin panel hidden · ctrl+x ctrl+a or click to show` |
| Dialog open | a permission question or a panel stands in the prompt's place | nothing of the band |

In fullscreen the prompt and the band together take at most half of the screen's rows. In the classic screen the band may take as many rows as the screen has. `maxRows` tells the mod this number. In the classic screen the line of a collapsed band ends after the keys: `▸ plugin panel hidden · ctrl+x ctrl+a to show`. `bodyColumns` is the screen's width less 5. Collapsing holds for the Session. A Button of the band is pressed by its `hotkey` when the band has the focus. A hotkey that is one digit also works while the prompt is empty. When two mods use the same hotkey, it presses neither.

#### S5 Lines that a mod writes

| Line | Where | Looks |
|---|---|---|
| Toast, fullscreen | a small box at the top right of the transcript, the newest at the bottom | the plugin's name, dim, then the text |
| Toast, classic, or with `place: 'bar'` | one line in the place of notices above the prompt | the text |
| Status | one row for each plugin directly above the footer | dim, cut at the screen's width |
| Log | a line of the transcript | dim, as a system notice |
| Hint line | the footer | what the mod gives, or Ryuzi's own line with the mod's `tail` dim at its end |
| Mod switched off | a line of the transcript | dim |

A toast goes after its time. A click removes it, and the pointer over it holds it. While the shown pane was opened with `holdToasts`, toasts wait.

Copy:

- Switched off, time: `The mod of claude-security ran for 5 seconds without a pause, so Ryuzi switched it off for this session. /reload-plugins starts it again.`
- Switched off, memory: `The mod of claude-security used more than 128 MB of memory, so Ryuzi switched it off for this session. /reload-plugins starts it again.`

#### How the elements look

| Element | On the screen |
|---|---|
| Box | no mark of its own. Without props it lays its children in a row, does not grow and may shrink |
| Text | wraps at words unless `wrap` says otherwise |
| Button | `[ label ]`, and with `hotkey` `[ m: label ]`. With `plain` no brackets: `m: label` or `label`. `primary` is in the theme's accent colour. With the focus it is inverse. Children of text stand in the label's place. With a Box among its children it has no brackets, and a bar in one column at its left shows the focus |
| Input | its label, then the text, or the placeholder dim. Enter submits. `rows` gives it that many lines |
| Code | coloured as code in the transcript, with line numbers from `startLine` when that is given. `diff` looks as Ryuzi's diffs do |
| Raster | its cells. What does not fit is cut |

Box takes any child, and Text takes text and other Texts. Button takes text, Texts and Boxes. Input, Code and Raster take none. The props `hotkey` and `action` must name a key and an action as the contract says, and another value makes the tree invalid. `action` changes nothing in the drawing.

The theme keys are those of the reference, and Ryuzi's theme gives each its colour. The key `claude` is the accent colour.

The hint line never takes the keys. A Button in it is pressed with a click or by its `action`.

#### S6 Install, update and the Errors tab

| Place | When | Copy |
|---|---|---|
| The output of `plugin install`, and the same answer in `/plugin` | the plugin has a mod | `This plugin brings a mod: code that runs inside Ryuzi with your rights and does not ask.` |
| The output of `plugin update`, and the same answer in `/plugin` | the new version has a mod and the old one had none | the same line |
| Install, and the Errors tab | the mod names parts that Ryuzi lacks | `Ryuzi does not have everything this mod uses: $.model.complete, session.append, Markdown. The rest of it runs.` |
| The Errors tab, `plugin_errors` and the debug log | the mod did not load | `The mod did not load: <reason>. The rest of the plugin is loaded.` |

The list names at most 10 parts and ends with `and 4 more` when there are more. With `--json`, the install carries the two lines as the fields `modWarning` and `modMissing`, and prints nothing beside its object. In `plugin_errors` the entry has the type `generic-error`, the plugin's name and the path of the mod's file.

The reasons, each with the file and the line where there is one:

- the file is not there, lies outside the plugin's folder, or has another ending,
- a file is over 1 MiB, or the files together are over 8 MiB,
- `modules` names more than one file,
- a syntax error,
- an import of something other than the plugin's own files and `claude-code`, or an `import()`,
- no `register` is exported, or `register` threw, with its message,
- a required option has no value, or a value does not fit its option, with the option's name,
- a hook names an event that 2.1.358 does not have,
- loading took longer than 10 seconds.

### API contract

The file [contracts/mods.d.ts](contracts/mods.d.ts) is the contract. It holds the module's shape, the events with their fields and answers, and the elements with their props. It also holds `$`, the library under the name `claude-code`, and the globals. A name of 2.1.358 that is not in it is a missing part (R11).

#### Events

| Event | When Ryuzi raises it | What a hook may answer |
|---|---|---|
| `session.start` | once for each load of a mod, never at `/clear` | nothing that changes the Session |
| `session.end` | at the end of the program, at `/clear`, at a resume inside the shell, and with `unload` | nothing; the time is R10's |
| `prompt.submit` | a prompt is about to become a Turn or to enter one, before the UserPromptSubmit commands | another text, more `context`, or `{ drop }` with a reason that the user sees |
| `turn.start` | after `prompt.submit` and the commands, before the first request to the Model | nothing that changes the Turn |
| `turn.complete` | the Turn has ended: answered, stopped, refused or failed | `text`, which stands under the answer |
| `tool.call` | a tool is about to run (R19) | another input, `{ deny }`, another result, or more `context` for the Model |
| `agent.spawn` | a sub-agent or a workflow's agent is about to start | another Model, or `{ deny }` |
| `command.run` | the user or a mod runs a slash command, built-in ones included | other `args`, or `text` as the command's output |
| `ui.render` | a place needs its tree | a tree, other props, or the answer of `next` |
| `ui.close` | a pane is about to close | without `next` the pane stays open, except for `unload`. With `{ deny }` the mod's own `$.ui.close` rejects with that text |

`session.attach` and `session.detach` are accepted and never raised, because Ryuzi has no client that attaches.

- A hook cannot change the fields that say which thing `e` is about: `tool`, `tool_use_id`, `agentId`, `turnId`, `sessionId`, `component`, `requestId` and `id`. An `e` passed on with another value there is a wrong shape (R13).
- Until the hooks of `turn.start` have ended, the Turn's first request waits, and an agent's waits at most 3 seconds.
- `result` of a tool call is the value that the PostToolUse commands get as `tool_response`, and `text` is what the Model reads. Context that a mod adds reaches the Model after the result and is not shown.
- `ui.render` for `Pane` and `AbovePrompt` is raised for the mod that owns the place. `PromptHint` is raised for every mod that hooks it, in the order of R12.
- Escape during a Turn aborts `next.signal` of the hooks that the Turn waits for. What such a hook answers later is ignored.
- A hook may wait for its calls on `$` as long as the table of limits says. Where the table names no limit for its event, Escape ends the wait.
- `next.origin` and the `provider` of Ryuzi's own things are `{ plugin: 'engine', tier: 'core' }`, as in the reference.

#### Calls

| Noun | Members | Notes for the builder |
|---|---|---|
| `plugin` | `name`, `root` | values, not calls |
| `ui` | `invalidate`, `blit`, `resolve`, `log`, `toast`, `status`, `open`, `close` | `open` of an id that another plugin holds rejects and names that plugin |
| `prompt` | `submit`, `fill` | `submit` answers when the prompt enters its Turn, with what the `prompt.submit` hooks made of it. Called from a hook that a command or a Turn waits for, it answers as soon as the prompt is queued, because otherwise each would wait for the other. `fill` answers `isFilled: false` in a print run (`no_composer`) and while a dialog is open (`dialog`) |
| `turn` | `abort` | rejects when the id is not that of the running Turn, and names both |
| `command` | `register` | a name or alias of a built-in command or of another mod's command rejects; the same name again replaces the mod's own |
| `config` | `list` | the rows that `/config` shows. Ryuzi has no `/config` before f09/24, and until then the list has one row, `theme`. Its kind is `choice`, its value the theme's name in the settings, and its options the names of Ryuzi's themes |
| `settings` | `read` | the settings in force, or one source's, as they stand in the files. A source without a file answers `{}`, and so does `policy` until f09/26 reads managed settings. One `key` that no setting holds is `undefined` |
| `session` | `version`, `surfaces` | R22; `['terminal']` in the shell and `[]` in a print run |
| `env` | `get` | the name must stand as a literal in the mod's files; another name rejects |
| `fs` | `read`, `write`, `remove`, `rename`, `copy`, `list`, `exists`, `stat`, `ancestors` | paths are relative to the Session's working directory or absolute; network paths reject |
| `store` | `get`, `set`, `delete`, `keys` | the plugin's own, shared by all Sessions |
| `state` | `get`, `set` | a mod writes only its own values; a write while drawing rejects |
| `clock` | `now`, `sleep`, `after`, `every` | timers stop when the mod unloads |

A call that Ryuzi refuses or cannot carry out rejects with an `Error`. Its message names the member and the reason in Ryuzi's words. This covers a value over its limit, a wrong argument, a taken name and a file that cannot be read as JSON. When the system refused a call of `fs`, the message ends in ` failed: ` and the system's code, such as `ENOENT` or `EACCES`. Mods read this ending.

In a print run `$.ui.log` writes a record `{"type":"system","subtype":"ui_log","plugin":…,"text":…}` with `stream-json` and goes to the debug log otherwise. `toast` and `status` go to the debug log. `open` answers `{ isPlaced: false }` with the reason that there is no screen.

### Data model

No table changes. Three places gain data:

| Data | Where | Shape | Life |
|---|---|---|---|
| A lasting value of `$.state` | the Session's journal, a new kind of record | `plugin`, `key`, `id` when there is one, `value` | written once a Turn for each value that changed; the last record counts; a record without a value ends it |
| The store of a plugin | `plugins/store/<plugin id>.json` in Ryuzi's profile | each key with its `value` and its `version`, in the order the keys were set | shared by Sessions under a lock; removed by an uninstall that removes the plugin's data folder, and kept by one that keeps it |
| Panes that the user opened | `pluginPanes.asked` in Ryuzi's global state file | a list of `plugin` and `id`, at most 64, the newest last | an entry goes when the user closes that pane |

An older Ryuzi that reads a journal with the new record skips it. When it resumes such a Session, it does not bring back a permission mode that was chosen before the record, and starts in the mode of the settings. That is how it treats every record that it does not know. A mod may put personal data into these places. Ryuzi adds none.

### Modules and interfaces

- **The port for mods** (application layer of the engine, new). It offers four things: load these plugins with this host, raise this event around that step, end one mod, and end them all. It names no JavaScript type. A step of the engine is passed in as the bottom of the chain, so that the port can wrap it.
- **The host** (application layer, new). It is the other direction: what `$` needs from Ryuzi, one operation for each member. The engine serves `fs`, `store`, `state`, `settings`, `env`, `turn` and `session`. The Client serves `ui`, `prompt`, `command` and `config`. A Client without a screen serves them as the paragraph on print runs says.
- **The QuickJS adapter for mods** (output adapter, new). It holds the threads, the module loader, Oxc, the globals, the bounds and the table of names from the contract. It shares no runtime with the workflow adapter.
- **The chain and the commands.** The mods' chain stands outside the run of `PromptHooks`, and no lock of that run is held while a mod runs. Otherwise a call on `$` from a hook could wait for itself forever.
- **The pane host** (shell, new). It owns the column and the place above the prompt, the tabs, the focus and the sizes. The `/diff` column becomes one occupant, and a mod's pane is another.
- **The element painter** (shell, new). A pure function from a tree and a width to cells, with the places of its buttons, fields, hover groups and Rasters. Panes, the band and the hint line use it.

## Behaviour, edge cases and errors

Loading:

- A link inside the plugin's folder that leads outside is refused.
- `./view.js` finds `view.ts` or `view.tsx` when there is no `view.js`, and a folder finds its `index` file. The order is the one in [research/runtime.md](research/runtime.md), "Resolution".
- `register` that ends without adding a hook is no failure.
- A mod that loads in a Session of `-p` and then adds commands offers them to that run's prompt (R23).
- A plugin whose mod failed keeps its commands, skills, agents and servers. Its settings hooks run too.

Hooks:

- `on` with an event name of 2.1.358 that Ryuzi does not raise is accepted. A name that 2.1.358 does not have makes the mod fail to load.
- `on` with a pattern such as `*` or `prompt.*` is accepted, hears nothing, and is listed as missing.
- `next` called twice on `tool.call` runs the tool twice, as in the reference. Inside `.catch`, a second `next` gives the first result again and runs nothing.
- A hook that answers while `next` is still running aborts what runs beneath.
- A mod that is switched off while a tool call waits in its hook: the call goes on as if the hook were skipped. When the hook had called `next`, the result of that call stands.
- A `tool.call` hook without `.catch` is no safe guard (R13). The Errors tab says nothing about it.
- A prompt that a mod submits runs the chain of `prompt.submit` except the hook that sent it. A mod that submits a prompt for each prompt therefore does not feed itself, but two such mods can feed each other. So can a mod that submits one at each `turn.complete`. Escape and `/plugin` stop them in the shell, and `--max-turns` and Ctrl+C in a print run.
- `$.turn.abort` leaves no line about an interruption by the user.

Screen:

- A tree of more elements or text than the limits is invalid.
- A width of 0 or a Box wider than the pane is cut at the edge. Ryuzi never lays out past the pane's own columns.
- A character two cells wide that does not fit in the last cell is left out, and a space stands there.
- Control characters in a mod's text are not sent to the terminal.
- A colour name that Ryuzi's theme does not have is drawn in the default colour. In a terminal without 24-bit colour, Raster colours become the nearest ones it has, as other colours do today.
- `onPress` and `onInput` of a place that was drawn anew act on the handlers of the newest tree. Ryuzi finds a button again by its key.
- A press in a mod that is busy waits. The button shows no change until the mod draws.
- `$.ui.blit` for a Raster that is not on the screen, or with another size, answers `{ deny }`.
- Ryuzi counts a pane as asked for by the user after one of these acts:
  - a command that the user typed,
  - a prompt that the user typed,
  - a press or an input in the mod's own drawing.

  The mod's hook or handler for the act must still run when the mod calls `$.ui.open`, or have ended less than 1 second before.
- A mod that opens two panes with one id has one pane.
- In fullscreen below 110 columns `/diff` answers as it does today, and opens no tab above the prompt.
- The terminal becomes narrower than 110 columns: the column closes and the shown pane stands above the prompt. It returns when the terminal is wide again. When the changes of `/diff` are the shown tab, their box about the narrow screen stands there as today, and `ctrl+x tab` goes to the mods' panes.
- `isPromptCovered` is `true` while a dialog, a panel or the search stands in the prompt's place.

Data:

- A store file that does not parse: every call of `$.store` rejects with the file's path, and Ryuzi does not overwrite it.
- Two Sessions that write one key: the later write wins. With `ifVersion` the later one answers `isSet: false`.
- A mod that reads `$.state` of the plugin `engine`, which holds the reference's own values, gets `undefined` at version 0.

## Testing decisions

Seams are those of the root spec ([product-parity](../2026-12-17-product-parity/spec.md), "Testing decisions").

- **AS5**, a versioned plugin folder in a temporary profile, drives everything that needs no screen: loading, every event, every call, the bounds, the failures, `-p` and `stream-json`. The test mods are Ryuzi's own. They report with `$.ui.log` and with files.
- **AS2**, a terminal on conhost, drives the screens S1 to S6: places, tabs, keys, mouse, redraw, narrow and wide terminals, the classic screen and the screen reader.
- The element painter gets tests at its own interface: a tree and a width go in, and cells come out. The props of Box alone have too many combinations for a terminal test each.
- One test reads `contracts/mods.d.ts` and compares its names with the table that the adapter uses. So the list of missing parts cannot lie.
- SC3 is checked by a list in the test folder that names, for each member, the test that uses it. A test fails when a member has no entry.
- Where the types of 2.1.358 leave a drawing open, a recording of the same test mod in Claude Code 2.1.358 settles it. It is made with the capture tools that the repository has. What the words of this spec and the comments of the contract settle needs no recording.
- SC5 and R15 run with shorter bounds in the default lane, and once with the real ones.
- SC1 and SC2 are run by hand on a real Provider and recorded in the pull request with pictures of the screen. They cost tokens, so each run needs the owner's yes.
- R36 and R37 are measured by hand and written into the pull request.
- Not tested: speed on a slow PC, and mods other than our own and the two published ones.

## Rollout

- There is no switch for the feature. `--safe-mode`, `disableAllHooks` and switching the plugin off turn mods off for a user.
- The parts are built in the order below, and each works without the later ones. Until a part is there, it is on the list of missing parts.
  1. Loading, with its failures and the list of missing parts.
  2. Events.
  3. Calls that need no screen.
  4. The pane, its tabs and the elements.
  5. The band, the hint line and the lines of S5.
  6. The check with the two published mods.
- This spec replaces ticket f10/73. The ticket that loads the first mod withdraws it. When f10/73 was built before that, its message goes with that ticket.
- The ledger row of R80 in F10 gets the new tests as proof. The row also holds `plugin test`, which belongs to the second spec, so it stays `partial`.
- R9 and R15 need `/reload-plugins`, which f10/40 builds. The warning at an update (R6) needs `plugin update`, which f10/36 builds. What the user set for `options` (R3) needs f10/29. Until then a new Session stands in for the reload, and `options` holds the defaults and what `pluginConfigs` in the settings has.
- To back out, revert the loading. The journal record, the store files and `pluginPanes` can stay, because nothing else reads them.

## Decision log

"Part" names the part of the design that the owner read and accepted on 2027-01-02. A call that stood in such a part is marked so.

| # | Decision | Options | Recommended | Decided by |
|---|---|---|---|---|
| D1 | Mods get a spec of their own now | now; after the first release; never | now | user (2027-01-01) |
| D2 | The aim is that existing mods of Claude Code run unchanged, panels included | that; only hooks without panels; an interface of Ryuzi's own | that | user |
| D3 | Three specs in this order: existing mods run; the Model writes mods; the rest of the interface | three; one large | three | user |
| D4 | A mod's own calls ask nothing, and the permission rules do not bind them, as in Claude Code | as there; ask for each call | as there | user |
| D5 | One line warns at the install of a plugin with a mod | a line; a question; nothing | a line | user |
| D6 | The line also comes at an update that brings a mod for the first time | yes; only at install | yes | user |
| D7 | Mods run in QuickJS, and V8 is not added | QuickJS; V8 in the executable; V8 in a helper process | V8 in a helper first, then QuickJS after the figures on size and memory | user |
| D8 | Each mod has its own runtime and thread | one each; one for all | one each | user (with D7) |
| D9 | A mod that lacks something in Ryuzi still runs, and the install and the Errors tab list what is missing | run and list; do not load | run and list | user |
| D10 | One dim line tells the user when a running mod was switched off | a line; only the debug log | a line | user |
| D11 | An open `/diff` and a mod's pane are tabs in one column | tabs; the newest replaces the other | tabs | user |
| D12 | The first prompt waits for the mods at most 10 s | 10 s; no wait; no limit | 10 s | agent's call (part 1) |
| D13 | A mod that has not loaded after these 10 s counts as failed | failed; loads on | failed: the user gets a clear state | agent's call |
| D14 | The vendor's remote switch for mods is not copied | copy; leave out | leave out: it is a hosted service of the vendor | agent's call |
| D15 | Managed switches such as `allowManagedModsOnly` wait for f09/26, which reads managed settings | wait; build here | wait | agent's call (part 1) |
| D16 | Time limits are those of the reference without a JIT: 40 s for a hook and 15 s for `.catch` | those; 10 s and 1 s | those: QuickJS has no JIT | agent's call (part 2) |
| D17 | 5 s without giving way switches a mod off | 5 s; 30 s as for workflows | 5 s, as the reference ends its worker | agent's call (part 2) |
| D18 | 128 MiB of memory for a mod | 64, 128, 256 MiB; none as the reference | 128 MiB: the two mods hold under 1 MB | agent's call (part 2) |
| D19 | `toLocaleString` for `en-US` comes from Ryuzi, and `Intl` does not exist | that; all of `Intl`; nothing | that: a published mod calls it twice | agent's call (part 2) |
| D20 | `console` and the four timers exist, though the types of 2.1.358 leave them out | give; leave out | give: the reference's code has them, and a mod that uses them works | agent's call (part 2) |
| D21 | The parts of this spec are what the two published mods use, and all of `fs`, `store`, `state` and `clock` | that; everything; only what they use | that | agent's call (part 3) |
| D22 | The events `classic.*` go to the third spec | third spec; now | third spec: neither mod uses them | agent's call (part 3) |
| D23 | `$.session.version()` answers `2.1.358` | that; Ryuzi's own version | that: `claude-security` draws nothing below 2.1.292 | agent's call (part 3) |
| D24 | The mods' `tool.call` stands before the commands and the permission rules | before; after | before, as in the reference | agent's call (part 3) |
| D25 | The elements Select, Link, Markdown and Progress go to the second spec | second; now; third | second: a mod that the Model writes will want them | agent's call (part 4) |
| D26 | The elements Client and Image go to the third spec | third; now | third | agent's call (part 4) |
| D27 | With the screen reader, a pane is plain text without a Raster | text; nothing | text | agent's call (part 4) |
| D28 | With the screen reader, a redraw writes nothing by itself | nothing; the text again | nothing: a map that changes each second would never let the reader finish | agent's call |
| D29 | A missing member throws a `TypeError` that names it | throw with the name; leave the member undefined | throw: an undefined member gives a message without the name. A mod that tests for the member before it calls finds one | agent's call |
| D30 | An event name that 2.1.358 does not have makes the mod fail to load | fail; ignore | fail, as in the reference | agent's call |
| D31 | Name patterns for `on` go to the third spec | third; now | third: neither mod uses them | agent's call |
| D32 | Hooks on another mod's calls, buttons, panes and rows go to the third spec. `on('fs.read', …)` and a matcher with another `plugin` are accepted and hear nothing | third; now | third | agent's call |
| D33 | `session.attach` and `session.detach` are not listed as missing | list; do not list | do not list: a mod without them lacks nothing in Ryuzi | agent's call |
| D34 | The missing parts do not stand in `plugin_errors` | there too; only install and Errors tab | only those: a program that reads the field takes an entry for a plugin that did not load | agent's call |
| D35 | A tree has at most 20,000 elements and 64 levels | these; other figures | these: the reference has a limit, and its figure was not found | agent's call |
| D36 | The store is a file under `plugins/store`, beside the data folders | there; inside the plugin's data folder | there: a plugin's own scripts write into the data folder | agent's call |
| D37 | `placement` of `$.ui.open` is taken and has no effect | no effect; refuse | no effect: the pane is usable without it | agent's call |
| D38 | The library under `claude-code` (`atom`, `derive`, `memberOf`, `read`, `update`) is in this spec | now; second spec | now: it is how `$.state` is meant to be used | agent's call |
| D39 | The values of the plugin `engine` in `$.state` go to the third spec | third; now | third | agent's call |
| D40 | A colour name that the theme lacks is drawn in the default colour | default colour; invalid tree | default colour: a wrong colour costs less than a lost pane | agent's call |
| D41 | `toast` and `status` in a print run go to the debug log | debug log; a record | debug log: hosts that could draw them belong to the third spec | agent's call |
| D42 | The executable may grow by 5 MB | 4, 5, 10 MB | 5 MB: 3.7 MB were measured for the libraries alone | agent's call |
| D43 | A frame with a Raster may take 2 ms longer | 1, 2, 5 ms | 2 ms | agent's call |
| D44 | An open counts as the user's while the hook or handler of the user's act runs, and for 1 second after | that; follow the act through each promise, as the reference seems to | that: it is simple, and a wrong guess only shows a pane on a narrower screen | agent's call |
| D45 | A hook that the Turn or a command waits for gets its answer from `$.prompt.submit` at once | at once; when the prompt enters its Turn | at once: a command that waits for its prompt would otherwise never end, and the prompt would never start | agent's call |
| D46 | `$.config.list` has the row `theme` alone until f09/24 builds `/config` | that; a row for each setting now | that: the rows, labels and options are decided there, and neither mod reads another row | agent's call, and it narrows part 3 |
| D47 | A print run stays until a waiting prompt of a mod has had its Turn | stay; end | stay: the prompt would be lost without a word | agent's call |
| D48 | A pane outlives a new start of its mod | stay with the last tree; close and open again | stay: the user placed and sized it | agent's call |
| D49 | Changes that open by themselves get a tab and do not take the place of a mod's pane | that; they become the shown tab | that: a running map should not vanish because a file changed | agent's call |
| D50 | `ctrl+x tab` visits the panes, then the band, then the prompt | that; the band first | that | agent's call |
| D51 | The classic screen gets no mouse for panes | none; add it | none: it has none today | agent's call |
| D52 | With the screen reader, band, toast, log, status and hint line are text | text; nothing | text, each where Ryuzi writes such lines today | agent's call |
| D53 | The speed of the shell was mended first, as work of its own | first; within this spec | first | user (done: pull request 257) |
| D54 | `$.settings.read` answers `{}` for a source without a file, and for `policy` until f09/26 | `{}`; `undefined` | `{}`, as the types of 2.1.358 say: a mod that reads a key of the answer would fail on `undefined` | agent's call, found while the tickets were cut |
| D55 | A required option without a value, or a value that does not fit its option, keeps the mod from loading. An option with neither is an empty text | that; hand `undefined` to the mod | that, as the reference does | agent's call, found while the tickets were cut |
| D56 | The settings of a Workspace cannot set an option | that; read them too | that, as the reference does: a repository should not steer a mod that the user installed | agent's call, found while the tickets were cut |
| D57 | The `value` of a pane that closes has at most 100,000 characters | that; no limit | that, as the types of 2.1.358 say | agent's call, found while the tickets were cut |

## Left to the builder

- How a thread of a mod waits and how calls are passed, as long as an idle mod uses no processor time.
- Whether translated files are cached, and where.
- How the names in a mod's files are found for the list of missing parts. It must find a member spelled as `$.fs.read`, an event spelled as the first argument of `on`, and a name taken from `$.ui.resolve(e)`. It need not find a name that a mod builds while it runs.
- Where the Input shows its `submitLabel`, and every other drawing that neither the types nor this spec settle. The recording under "Testing decisions" decides it.
- The names of the new files, types and test mods.
- How many crates of Oxc are used, within R36.

## Out of scope

- The second spec, in which the Model writes mods:
  - the question before such a mod runs, and loading it again when a file is saved,
  - the types written beside a mod, `plugin test`, and the checks of `plugin validate`,
  - the bundled skill `plugin-authoring` (f10/84), and the elements of D25.
- The third spec, which brings the rest:
  - the other nouns of `$`, and the other members of the nouns above,
  - the other events, `classic.*`, patterns, and hooks on other mods,
  - the other places: beside the prompt, behind the screen, rows of the transcript, the status line, and a pane over the whole window,
  - Client, Image and WebAssembly.
- Elements and nouns that only a desktop or a phone draws. They stand on the list of missing parts.
- The commands of settings hooks that the two plugins also bring, such as UserPromptExpansion and StopFailure. Tickets of F10 build them.
- `/config` as a menu. `$.config.list` reads the same settings without it.

## Open questions

None.

## Links

- Contract: [contracts/mods.d.ts](contracts/mods.d.ts)
- Sketches: [mockups/pane-and-band.txt](mockups/pane-and-band.txt)
- The reference: [events](research/events.md), [calls](research/nouns.md), [drawing](research/drawing.md), [the engine of a mod](research/runtime.md), [from folder to Session](research/lifecycle.md)
- Ryuzi: [engine](research/ryuzi-engine.md), [shell](research/ryuzi-shell.md)
- Engines and translators compared: [research/practice.md](research/practice.md), measured: [research/measurements.md](research/measurements.md)
- F10: [spec](../2026-12-18-f10-extensions-and-hooks/spec.md), rows R80 and R42
- This spec replaces [f10/73](../2026-12-18-f10-extensions-and-hooks/tickets/73-plugins-run-mods.md), and [f10/84](../2026-12-18-f10-extensions-and-hooks/tickets/84-plugin-authoring-teaches-the-model-to-write-a-mod.md) waits for the second spec
- Decisions: [ADR 0046](../../adr/0046-keep-the-comparators-extension-vocabulary-under-ryuzis-names.md), [ADR 0074](../../adr/0074-keep-one-executable-in-layers-with-dependencies-pointing-inward.md), [ADR 0085](../../adr/0085-run-highlight-js-in-quickjs.md), [ADR 0088](../../adr/0088-run-workflow-scripts-in-a-bounded-quickjs-context.md), [ADR 0103](../../adr/0103-follow-2-1-358-and-read-the-code-of-2-1-337.md)
