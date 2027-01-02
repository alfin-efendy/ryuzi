---
id: mods/17
type: story
title: "A mod reads its options, the settings and the release"
status: ready-for-agent
blocked_by: [06]
covers: [R3, R20, R22]
areas: [mods/reads]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: A mod reads its options, the settings and the release

## Outcome

A mod gets the options that its plugin declares, with what the user set for them. It can read the settings, a variable of the environment and the release that Ryuzi follows. Demo path: put `{"pluginConfigs": {"demo": {"options": {"panel": "off"}}}}` into the user settings, run a mod that logs `options.panel` and `(await $.session.version()).version`, and read `off` and `2.1.358`.

## Why

Both published mods read their options first, and `claude-security` draws nothing below release 2.1.292. Spec: mods R3, R20 (`session`, `settings`, `env`, `config`), R22.

## Interfaces

Consumes (exists at this ticket's base):
- the host, with one operation for each member of `$` that Ryuzi serves (from 01)
- the entry of a mod that did not load: type `generic-error`, the plugin's name, the path of the mod's file, and the message `The mod did not load: <reason>. The rest of the plugin is loaded.` (from 01)
- the scan of a mod's files, which gives the names that the mod uses and the literal names that it passes to `$.env.get` (from 06)
- The settings files with their sources, and the environment that a Bash command gets (existing).
Produces (exact, because 41 and 43 build on it):
- the options of a mod, which `register` gets as its second argument
- `$.settings.read`, `$.env.get`, `$.session.version`, `$.session.surfaces` and `$.config.list`

## Acceptance criteria

- [ ] AC1 Given a `userConfig` with a text, a number, a switch and a list, each with a `default`, then `register(on, options)` gets these values. A value in `pluginConfigs.<plugin>.options` of the user's settings or of `--settings` takes the place of its default, and one in the Workspace's settings does not. The options of a `--plugin-dir` plugin stand under its name or under `<name>@inline`. Verify: a test at AS5 for an installed plugin and one for a folder.
- [ ] AC2 Given an option with neither a default nor a value, then it is `''`. Given a stored text outside the declared `options`, then the default applies. Given a `required` option without a value, a text for a number, or a number over its `max`, then the mod does not load and the reason names the option. Verify: a test at AS5 for the five.
- [ ] AC3 Given `$.settings.read()`, then it answers the settings in force as plain data. With `source` it answers what that source's file holds, `{}` for a source without a file, and `{}` for `policy`. With `key` it answers that key's value, or `undefined` when no setting holds it. Verify: a test at AS5 with a user file and a project file.
- [ ] AC4 Given `$.env.get('NAME')`, then it answers the value that a Bash command of the Session would have, the `env` of the settings included, or `undefined`. Given a name that the mod builds while it runs, then the call rejects and the message names `$.env.get`. Verify: a test at AS5 for both.
- [ ] AC5 Given `$.session.version()`, then it answers `{ version: '2.1.358' }`, and `ryuzi --version` is unchanged. `$.session.surfaces()` answers `['terminal']` in the shell and `[]` in a print run. Verify: a test at AS5 and one at AS2.
- [ ] AC6 Given `$.config.list()`, then it answers one row with the key `theme`, the kind `choice`, `isLocked: false` and the provider `{ plugin: 'engine', tier: 'core' }`. Its value is the theme's name in the settings, and its options are the names of Ryuzi's themes. Verify: a test at AS5 with a theme of the user's own.

## Test seam

AS5 of the root spec with settings files in a temporary profile, and AS2 for the shell's answer.

## Edge cases to pin

- A variable that holds a credential is given as the contract says, and it appears in no log line of Ryuzi.
- A settings file that does not parse: the read answers what Ryuzi itself uses then.
- `plugin.json` without a `userConfig`: `options` is an empty object, whatever the settings hold.

## Scope

Owns: mods/reads.
Touches shared: the plugin manifest reader, the table of names and the coverage list (its own blocks).
Out of scope: setting an option and the store of sensitive ones, which are f10-extensions-and-hooks/29 and f10-extensions-and-hooks/68. A sensitive option has no value until then. The rows of `/config`, which are f09-settings-and-policy/24.

## Hints (may be stale)

- `settings_variable` and `user_theme` in `crates/ryuzi-engine/src/adapters/output/settings.rs`, and `themes.rs` beside it.

## Open questions

None.
