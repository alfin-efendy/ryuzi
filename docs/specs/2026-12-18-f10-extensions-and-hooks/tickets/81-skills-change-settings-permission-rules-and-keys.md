---
id: f10-extensions-and-hooks/81
type: story
title: "Skills change settings, permission rules and keys"
status: ready-for-agent
blocked_by: [25]
covers: [R42]
areas: [skills/settings]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 81: Skills change settings, permission rules and keys

## Outcome

The Model changes Ryuzi's own settings the right way: `/update-config` edits hooks, permissions and variables in the right settings file, `/fewer-permission-prompts` allows the harmless commands that the user approves again and again, and a request to rebind a key ends in a valid `keybindings.json`. Demo path: type `/update-config when you finish, play a sound` and read the Stop hook in the settings file.

## Why

Ryuzi has none of the three. Without them a Model answers "from now on ..." with a promise, where only a hook can keep it. Spec: f10-extensions-and-hooks R42, ADR 0109. What the reference does, by static reading of 2.1.337 (chunk-q28p4etq.js):

- `update-config` is for a person and for the Model. Its body tells which file is for which scope, the forms of `permissions`, `env`, `hooks` and the other keys, how a hook is written and tried, and it carries the schema of the settings file, as a file of the skill or in the body. `[hooks-only]` as the first word gives the part on hooks alone.
- `fewer-permission-prompts` is for both. It counts the Bash calls and the tool server calls of the earlier Sessions, drops what can change something, drops what runs without a question anyway, keeps about the twenty most used ones that were used three times or more, shows the list, and merges it into `permissions.allow` of the project's settings file. It touches no other key.
- `keybindings-help` is for the Model alone, and is offered while key bindings can be changed. Its body holds the file's form, the contexts, the actions with their default keys, and the keys that cannot be bound.

A fourth name belongs here. The list of bundled skills that an organization can keep holds `memory-types` (chunk-2zmtbxr0.js), and ADR 0109 puts it into the set. No module of 2.1.337 makes a skill of that name, and neither recorded listing holds it.

## Interfaces

Consumes (exists at this ticket's base):
- `the table of bundled skills` (from 25)
- The keys of the settings files that Ryuzi knows, with their types (existing, `crates/ryuzi-engine/src/adapters/output/settings.rs`), the key binding file with its contexts and actions (existing, F02), and the Session journals (existing, F06).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, then the requests and the records are recorded for: `/update-config` alone, with a sentence and with `[hooks-only]`; `/fewer-permission-prompts` in a profile with two earlier Sessions; a Skill call of each of the three; a typed `/keybindings-help`; a Skill call of `memory-types`; and the listing. The bodies are kept as their length, their headings and the names of keys, contexts and actions. Verify: the new fixture tests/fixtures/extensions/settings-skills-print.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given `update-config`, then the body names Ryuzi's files (`~/.ryuzi/settings.json`, `.ryuzi/settings.json` and `.ryuzi/settings.local.json`), the keys that Ryuzi acts on, and the rule to read a file before it is changed, to keep what is there, and to try a new hook once. The schema part is made from Ryuzi's own list of keys, so that no key is named that Ryuzi does not read. Verify: a test at AS1 reads the request and compares the names with the list in the code.
- [ ] AC3 Given `[hooks-only]`, then the body holds the part on hooks with the events that Ryuzi runs, and not the rest. Verify: a test at AS1 compares the events with the code's table.
- [ ] AC4 Given `/fewer-permission-prompts`, then the body holds the steps of the Why with Ryuzi's own list of commands that run without a question, and names the folder of this project's Sessions only. Given a scripted run that writes the list, then `permissions.allow` of `.ryuzi/settings.json` has the new rules and the old ones, and every other key is unchanged. Verify: a test at AS1 reads the request and compares the file before and after.
- [ ] AC5 Given `keybindings-help`, then only the Model is offered it, a typed name gets the recorded answer, and its body lists the contexts, the actions and the default keys from the code's own table, with the keys that Windows and the terminal keep for themselves. Verify: a test at AS1 compares the lists with the table.
- [ ] AC6 Given the recording of `memory-types`, when the reference offers such a skill, then Ryuzi offers one with the same starters, whose body tells in Ryuzi's words which kinds of memory there are and what is not saved, as the memory section of the system prompt does (f07-context-and-memory/30). When it does not, then Ryuzi ships none, and `/memory-types` gets a withdrawn row of its own in the spec, with the recording as its reason (ADR 0109, product-parity/D46). Verify: a test at AS1 for the case that holds, and read the spec and the surface list.
- [ ] AC7 `/update-config` and `/fewer-permission-prompts` were tried on a real Model on one task each: a Stop hook that writes a file, and a profile with four approved `git log` and three approved `npm test` calls. The hook runs at the next Stop, and only rules that change nothing were added. Verify: manual: the pull request names the Model and holds both settings files. The run needs the owner's yes.
- [ ] AC8 The ledger row of R42 cites the new fixture and tests and loses these skills from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with a fresh profile, observed through the requests and the settings files.

## Edge cases to pin

- A change of a settings file goes through the permission rules for protected files like any other write. The skill allows Read alone.
- A rule that would allow a program that can run any code, such as `Bash(python *)`, is never proposed.
- The journals hold what the user typed and read. The body says to count calls and to copy nothing else out of them.

## Scope

Owns: skills/settings.
Touches shared: none.
Out of scope: the settings themselves (F09), the key binding editor (F02), and `/permissions` (F08).

## Open questions

None.
