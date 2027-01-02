---
id: mods/01
type: story
title: "A mod in one JavaScript file runs in a print run"
status: ready-for-agent
blocked_by: []
covers: [R1, R3, R4, R14, SC4]
areas: [mods/load]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 01: A mod in one JavaScript file runs in a print run

## Outcome

A plugin that brings a mod in one JavaScript file has it run in a print run. Ryuzi calls its `register`, raises `session.start` for it and writes what it logs. Demo path: write a plugin folder whose `hooks/hooks.json` holds `"modules": ["./mod.js"]`, let the module call `$.ui.log` in a `session.start` hook, run `ryuzi --plugin-dir <folder> -p "hello" --output-format stream-json --verbose`, and read the record with the subtype `ui_log`.

## Why

The walking skeleton: one path from a plugin's folder to an effect that a caller sees. It brings the port, the host and the adapter that every later ticket widens. Spec: mods R1, R3, R4, R14, SC4.

## Interfaces

Consumes (exists at this ticket's base):
- The plugin loader, which reads `hooks` from `hooks/hooks.json` and ignores `modules` (existing).
- `rquickjs` 0.15.0 and the pattern of the workflow adapter: a port in the application layer, the engine's name only in an output adapter (existing, ADR 0074, ADR 0088).
- The records of `stream-json`, the field `plugin_errors` of `system/init` and the debug log (existing).
Produces (exact, because the later tickets build on it):
- the port for mods, with its four operations: load plugins with a host, raise an event around a step, end one mod, and end them all
- the host, with one operation for each member of `$` that Ryuzi serves
- the QuickJS adapter for mods, with one runtime and one thread for each mod
- the event `session.start` and the members `$.plugin`, `$.ui.log`
- the record `{"type":"system","subtype":"ui_log","plugin":…,"text":…}`
- the entry of a mod that did not load: type `generic-error`, the plugin's name, the path of the mod's file, and the message `The mod did not load: <reason>. The rest of the plugin is loaded.`

## Acceptance criteria

- [ ] AC1 Given a `--plugin-dir` folder and an installed plugin that is switched on, each with a mod in one `.js` file, when a print run starts, then each `register(on, options)` runs once and is awaited, and then `session.start` arrives once in each mod with `cwd`, `surface: null` and `isInteractive: false`. Verify: a test at AS5 whose mods write what they got with `$.ui.log`.
- [ ] AC2 Given a mod that calls `$.ui.log` with the text `loaded`, then `stream-json` has the record `{"type":"system","subtype":"ui_log","plugin":…,"text":…}` with the plugin's name and that text. With the output formats `text` and `json`, stdout is the same as without the mod, and the line stands in the debug log. Verify: a test at AS5 for the three formats.
- [ ] AC3 Given a text of 10,001 characters, then the record and the debug log each hold its first 10,000, which is what the types of 2.1.358 give a surface outside the terminal. Given `{ to: 'debug' }`, then there is no record and the line stands in the debug log. Verify: a test at AS5.
- [ ] AC4 Given two mods that each set a variable of the same name on `globalThis`, then neither sees the other's value, and each ran on a thread of its own. Verify: a test at the adapter's interface.
- [ ] AC5 Given a Session whose plugins have no mod, then no engine and no thread for mods is started, in a print run with and without plugins. Verify: a test at the port that counts the engines started.
- [ ] AC6 Given a module without an exported `register`, or whose `register` throws, then `plugin_errors` has the entry of a mod that did not load with that reason. The plugin's commands, skills, agents, servers and hooks are there, and the other plugin's mod runs. Verify: a test at AS5 for both.
- [ ] AC7 Given the test that keeps the engine's name inside an adapter, then it covers the new adapter's folder and the two new modules of the application layer. Verify: the test fails when `rquickjs` is written into the port's file, and passes without it.
- [ ] AC8 Ticket f10-extensions-and-hooks/73 is withdrawn: its status is `cancelled`, a line in its body names this ticket, and f10-extensions-and-hooks/84 covers what remains of R80. The ledger row of R80 has the state `partial`, names the new tests as proof and f10/84 as its ticket, and its gap names `plugin test`. `index.md` is regenerated with `make docs-index`. Verify: `make docs-check` prints no failure for that family folder, and `tickets.mjs check` for it reports only that the set changed after its approval, until the owner approves it again.

## Test seam

AS5 of the root spec: a versioned plugin folder in a temporary profile, a print run against the mock Provider, observed through stdout, the debug log and files. The adapter's own interface for AC4, and the port for AC5.

## Edge cases to pin

- A `hooks/hooks.json` with `modules` and no `hooks` is valid and gives no error.
- A `register` that adds no hook is no failure.
- `on` called after `register` ended and outside a `session.start` hook throws, and so does the same function added twice to one event.
- A mod that is loaded while the run ends does not hold the program.

## Scope

Owns: mods/load.
Touches shared: the plugin loader, the composition of the print run, the record writer, and the ticket set and ledger of F10 (AC8).
Out of scope: TypeScript and imports (03), the other reasons and the switches (04), and the shell (05). `options` is an empty object until 17.

## Hints (may be stale)

- `hook_files`, `load` and `load_with` in `crates/ryuzi-engine/src/adapters/output/plugins.rs`. A file with only `modules` counts zero hooks there, and the loader then skips it.
- The print run loads plugins in `apps/cli/src/main.rs`. `plugin_lists` in `apps/cli/src/adapters/input/print/records.rs` writes `plugin_errors` from `Inventory.failures`, and today a failure means a plugin that did not load.
- `only_the_adapter_names_the_engine` in `crates/ryuzi-engine/src/adapters/output/workflow/tests.rs`.
- The workflow adapter's metered allocator and its clock are private to it.

## Open questions

None.
