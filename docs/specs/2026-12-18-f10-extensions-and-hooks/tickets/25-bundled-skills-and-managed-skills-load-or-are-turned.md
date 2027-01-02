---
id: f10-extensions-and-hooks/25
type: story
title: "Bundled skills are listed, loaded and turned off, with /simplify as the first"
status: ready-for-agent
blocked_by: []
covers: [R42]
areas: [skills/bundled]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: Bundled skills are listed, loaded and turned off, with /simplify as the first

## Outcome

Ryuzi brings skills of its own. `/simplify` sends four sub-agents over the changed code and applies what they find, the Model can load the skill by itself, and one setting turns off everything that Ryuzi ships. Demo path: change a file in a git repository, type `/simplify` and see the four agents start; then set `disableBundledSkills` to `true` and see its row gone from the `/` menu.

## Why

ADR 0109 ships the reference's bundled skills that do not need the vendor, in Ryuzi's own words. Ryuzi has four of them as commands of its own table (`/debug`, `/batch`, `/loop` and `/deep-research`) and no other. The Skill tool loads only what comes from a file (`model_prompt` in `crates/ryuzi-engine/src/domain/command.rs`), so the Model cannot load `/loop`, which the reference offers to it. Nothing reads `disableBundledSkills`. Spec: f10-extensions-and-hooks R42.

What the reference does, by static reading of 2.1.337 and recordings of 2.1.337 and 2.1.358:

- A bundled skill has a name, a description for the Model, a shorter one for the menu and an argument hint, and it says who may start it: a person, the Model or both (chunk-aqaj5vq8.js, `Xu`).
- The `skills` of `system/init` in a fresh profile are, in this order: `deep-research`, `dataviz`, `update-config`, `verify`, `debug`, `code-review`, `simplify`, `batch`, `fewer-permission-prompts`, `doctor`, `loop`, `claude-api`, `workflow-authoring`, `run`, `run-skill-generator` and `plugin-authoring` (`tests/fixtures/background/batch-command-print.json`).
- The Model is offered fewer: `dataviz`, `update-config`, `keybindings-help`, `code-review`, `simplify`, `fewer-permission-prompts`, `loop`, `claude-api`, `workflow-authoring`, `run` and `plugin-authoring`, then the built-in commands `init` and `security-review` (evidence `003cce8b-ee2d-4a34-be96-5b1dbca93e74`).
- `disableBundledSkills` removes the bundled skills and workflows, keeps the built-in commands for a person but hides them from the Model, and leaves plugins and the user's and the project's own folders alone. Two entries stay in 2.1.358: `doctor`, and `plugin-authoring`, which the Model can still load (cases `off-key`, `off-key-call-plugin-authoring`).

The skills of ADR 0109 come in these tickets. Each ticket adds its skills to the frame that this one builds.

| Skill | Ticket |
|---|---|
| `simplify`, and `loop` for the Model | 25 |
| `code-review` | 75, 76 |
| `security-review` | 77 |
| `commit`, `pr` | 78 |
| `run`, `run-skill-generator` | 79 |
| `verify` | 80 |
| `update-config`, `fewer-permission-prompts`, `keybindings-help`, `memory-types` | 81 |
| `workflow-authoring` | 82 |
| `dataviz` | 83 |
| `plugin-authoring` | 84 |
| `eval-builder` | 85 |

## Interfaces

Consumes (exists at this ticket's base):
- The command table with `/debug`, `/batch` and `/loop`, their prompts, and the bundled workflow `/deep-research` (existing, `crates/ryuzi-engine/src/domain/command.rs`).
- The Skill tool, its listing in the request, and its rules `Skill(<name>)` (existing).
- The Agent tool with several calls in one reply, in print mode and in the shell (existing).

Produces (exact, because 75 and 77 to 85 build on it):
- `the table of bundled skills`: one entry for each skill with its name, its description for the Model, its menu row, its argument hint, who may start it, its allowed tools and the function that builds its body. The `/` menu, `system/init`, the Skill tool's listing, the Skill tool's load, `-p "/<name>"` and the switches all read this one table.

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: `tests/fixtures/extensions/bundled-skills-print.json` and `tests/fixtures/extensions/bundled-skills-120x40.json` hold the listings, the switches, the same name in three places, the Skill calls and `/simplify`, from 2.1.358. Verify: the fixtures exist and name the build, and `make docs-check` accepts them.
- [ ] AC2 Given a fresh profile, then the `/` menu, `system/init` and the Skill listing hold the bundled skills that Ryuzi has, in the recorded order and with the recorded argument hints: `simplify` and `loop` for a person and for the Model, `debug` and `batch` for a person alone. Verify: a test at AS1 and one at AS2 compare the fixtures. They leave out only the names of the tickets above that are still open, `doctor`, which is F15's, and `claude-api`, which Ryuzi does not ship.
- [ ] AC3 Given `/simplify [<target>]` typed by a person, or the skill loaded by the Skill tool, then the request carries a body in Ryuzi's words (ADR 0025, ADR 0079) with these facts: the change under review is the target, or else the branch against its upstream with the uncommitted changes; four sub-agents start in one reply, one each for reuse, simplification, efficiency and whether the change sits at the right level of the code, and each gets the diff; findings that name the same place are merged, and each one left is fixed; a finding is skipped when its fix would change intended behaviour, reach far beyond the diff or is wrong, and the reply says so; looking for bugs is the work of `/code-review`. Verify: a test at AS1 and one at AS2 read the request and look for each fact.
- [ ] AC4 Given a Session that does not offer the Agent tool, then the body asks for the four reviews one after another in the same context, and the reply has to say that it was one pass without sub-agents. Verify: a test at AS1 with `--disallowedTools Agent` reads the request.
- [ ] AC5 Given `disableBundledSkills` `true` in any settings source, or `RYUZI_DISABLE_BUNDLED_SKILLS` set, then `/simplify`, `/debug`, `/batch`, `/loop` and `/deep-research` are in no menu, no `system/init` and no listing, and a typed name and a Skill call get the recorded answers. In the shell a typed name sends no request and prints `Skill "<name>" is disabled via disableBundledSkills. Remove that setting to run it. If your organization set it, only an admin can remove it.` and `Args from /<name>: <arguments>`, with `Workflow` in place of `Skill` for `/deep-research` (`tty-simplify-off-args`, `tty-off-typed-others`). In print the request holds the prompt as typed and a reminder that gives the cause, in Ryuzi's words (`off-key-typed-simplify`). A Skill call gets `Unknown skill: <name>` (`off-key-call-simplify`). `/statusline` and the other built-in commands stay for a person and are not offered to the Model. The skills, commands and plugins of the user and the project are as before. Verify: a test at AS1 for the key and one for the variable, and one at AS2 for the menu.
- [ ] AC6 Given a skill or a command of the user, the project or a plugin with the name of a bundled skill, then the one that the recording shows runs, for a person and for the Model. Verify: a test at AS1 for each source.
- [ ] AC7 `/simplify` was tried on a real Model on one task: a repository with a function that repeats a helper of the same repository. The diff after the run uses the helper, and the tests of the repository pass. Verify: manual: the pull request names the Model and holds the diff. The run needs the owner's yes.
- [ ] AC8 The ledger row of R42 cites the new fixtures and tests, and its gap names only the skills of 75 to 85. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with a fresh profile, observed through `system/init` and the requests. AS2 on conhost for the menu and the shell.

## Edge cases to pin

- The reference's variables `CLAUDE_CODE_DISABLE_CLAUDE_API_SKILL` and `CLAUDE_CODE_DISABLE_CLAUDE_CODE_SKILL` are not read, because the two skills that they turn off are not shipped (ADR 0109).
- `/loop` is offered to the Model only while the Cron tools are on, as it is to a person today. Without them it leaves `system/init` and the listing, and a Skill call gets `Unknown skill: loop` (`no-cron`, `loop-no-cron-call`).
- A `Skill(simplify)` deny rule keeps the Model from loading the skill, and a person can still type it. The listing keeps its row, and the call gets `Skill execution blocked by permission rules` (`deny-call-simplify`, `deny-typed-simplify`).
- In print with no rule the Model loads `simplify`, and a call of `loop` is refused until `Skill(loop)` is allowed (`call-simplify`, `call-loop`, `call-loop-allowed`).
- A Skill call of `batch`, `debug` or `deep-research` is refused with `Skill <name> cannot be used with Skill tool due to disable-model-invocation. ...` (`call-batch`, whose text the fixture holds whole).
- A Skill call of `init` with bundled skills off gets `Skill init is disabled for model invocation by the disableBundledSkills setting or CLAUDE_CODE_DISABLE_BUNDLED_SKILLS env var` (`off-key-call-init`).
- The user's or the project's skill or command `simplify` replaces the bundled one, for a person and for the Model, also with bundled skills off. The skill's listing row moves to the front. A plugin's skill is `p25:simplify`, and `/simplify` stays the bundled one (`user-skill-typed`, `project-command-call`, `plugin-skill-typed`).
- A typed bundled skill sends the command tags and the body, with no `Base directory` line. A target puts `Review target: `<target>`` before the body (`typed-simplify-src`).
- The argument hints are `[<target>]`, `[interval] [prompt]`, `<instruction>` and `[issue description]` for `simplify`, `loop`, `batch` and `debug` (`tty-hints`).
- A sub-agent's Skill tool offers the same bundled skills as the main conversation's.
- Each entry makes the listing longer, so the tests of `tests/fixtures/extensions/skill-tool-print.json` and the listing budget of 19 name the set they expect.

## Scope

Owns: skills/bundled.
Touches shared: the command table and the Skill tool's listing.
Out of scope: the other skills of ADR 0109 (75 to 85), skills of the managed folder (74), `skillOverrides` (23), the listing budget (19), `/init`, which f07-context-and-memory/28 builds and then adds to the listing, `/doctor` (F15) and the vendor's catalog tools (F14).

## Open questions

None.
