---
id: f10-extensions-and-hooks/60
type: story
title: "A plugin's manifest names its own commands, agents, skills and hooks"
status: ready-for-agent
blocked_by: []
covers: [R49]
areas: [plugins/manifest-paths]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 60: A plugin's manifest names its own commands, agents, skills and hooks

## Outcome

A plugin whose `plugin.json` names its components by path, or writes them out in the manifest, contributes them as it does those of its default folders. Demo path: load a plugin whose manifest says `"commands": ["./tools/deploy.md"]` and run that command.

## Why

Ryuzi reads `commands/`, `skills/`, `agents/` and `hooks/hooks.json` of a plugin and ignores the manifest's own paths, so a plugin that lays its files out in another way loads without them and without a word. Spec: f10-extensions-and-hooks R49.

Static reading of the reference, which the recording confirms or corrects (chunk-w5hzhzjk.js, `LHi`, `Pr`, `Ir`):

- `commands` is a path, a list of paths, or a map from a name to `source` or `content` with `description`, `argumentHint`, `model` and `allowedTools`. An entry of the map needs exactly one of `source` and `content`.
- `agents` and `skills` are paths or lists of paths. `hooks` is a path, the hooks themselves, or a list of both, "in addition to those in hooks/hooks.json, if it exists".
- A path is relative to the plugin's folder and may not leave it.

## Interfaces

Consumes (exists at this ticket's base):
- The plugin reader, its manifest checks and its plugin errors in `system/init` (existing).
- The readers of a command file, a `SKILL.md`, an agent file and a hooks file (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in `--plugin-dir` runs, when the manifest names each of `commands`, `agents`, `skills` and `hooks` as a path, as a list and, where it may, written out in the manifest, then `system/init`, the listings and the effect of each component are recorded, with the default folder present and absent. Further cases: a path that does not exist, one that leads out of the plugin's folder, one with a wrong file extension, a command with both `source` and `content` and with neither, and a name that the default folder has too. The hooks start a shell, so the runs are made outside the harness's sandbox, as that file says. Verify: the new fixture tests/fixtures/extensions/plugin-manifest-paths-print.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given `commands` in each form, then the commands are offered under the recorded names with the description, hint, Model and allowed tools of the manifest, in print mode and in the shell. Verify: a test at AS5 for each form compares the fixture.
- [ ] AC3 Given `agents` and `skills` as a path and as a list, then the agent types and skills are offered as recorded, and the default folder adds to them or not as the fixture shows. Verify: a test at AS5 for each.
- [ ] AC4 Given `hooks` as a path, written out and as a list, then those hooks run beside the ones of `hooks/hooks.json` in the recorded order. Verify: a test at AS5 compares the hook log.
- [ ] AC5 Given each faulty case, then the plugin error of the fixture is reported, and what still loads is what the fixture shows. Verify: a test at AS5 for each case.
- [ ] AC6 Given a plugin installed from a marketplace, then the same paths are read from its copy. Verify: a test at AS5 installs one and runs its command.
- [ ] AC7 The ledger row of R49 cites the new fixture and tests and loses the manifest's paths from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS5 of the root spec: versioned plugin folders in a temporary profile, observed through `system/init`, the requests and the hook log.

## Edge cases to pin

- A path with `..`, an absolute path and a link out of the folder read nothing outside the plugin.
- Reading a manifest runs nothing, also when it holds hooks.

## Scope

Owns: plugins/manifest-paths.
Touches shared: the plugin reader `crates/ryuzi-engine/src/adapters/output/plugins.rs`.
Out of scope: `outputStyles` (42), `themes`, `lspServers`, `monitors`, `channels`, `settings` and `types` (28), `mcpServers` of a bundle (68), and the checks of `plugin validate` (38).

## Open questions

None.
