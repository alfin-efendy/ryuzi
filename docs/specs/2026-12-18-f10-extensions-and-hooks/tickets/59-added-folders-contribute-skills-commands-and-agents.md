---
id: f10-extensions-and-hooks/59
type: story
title: "Added folders contribute skills, commands and agents, and an oversized front matter does not load"
status: ready-for-agent
blocked_by: []
covers: [R32, R45, R73]
areas: [skills/added-folders]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 59: Added folders contribute skills, commands and agents, and an oversized front matter does not load

## Outcome

A folder that is added to the workspace brings its skills, commands and agents with it, and a project's or plugin's file with an oversized front matter is left out and named. Demo path: start with `--add-dir` on a folder that holds a skill and type `/`.

## Why

Ryuzi looks for skills, commands and agents in the profile, in the workspace and above it up to the repository's root, and nowhere else. Spec: f10-extensions-and-hooks R32, R45, R73.

- The reference loads them from added folders too: naming one with `--add-dir` at the start "also loads its skills and commands" (chunk-apeq4vjx.js), and its agents have the source `additionalDirectory`. The changelog says for 2.1.349: "Fixed skills and agents not loading from trusted folders listed in `permissions.additionalDirectories` in `.claude/settings.local.json`".
- The changelog says for 2.1.340: skills, commands and agents "from a project or plugin" do not load "if the frontmatter at the top of their file is over 64 KB; `/status` names the file". The strings of 2.1.358 add a second limit: `frontmatter is over 64 KB or has too many YAML aliases`. Ryuzi reads a front matter of any size in a file of up to 1 MiB.
- The changelog says for 2.1.354: "Windows: Changed project agents, commands and `.mcp.json` files that link to a network share to load once the folder is trusted". Ryuzi follows such a link whether the folder is trusted or not (`read_text` in `crates/ryuzi-engine/src/adapters/output/commands.rs`), and print mode reads a project's skills and commands without asking for the trust. Opening a share sends the user's Windows sign-in to the computer that the link names. The half about `.mcp.json` is f11-peer-and-control-protocols/05's.

## Interfaces

Consumes (exists at this ticket's base):
- The discovery of skills, commands and agent files, and its live watch (existing).
- `--add-dir`, `permissions.additionalDirectories` and `/add-dir`, with the trust rule for a workspace's own settings (existing, f09/R36, f09/R42, f09/R43).
- The Status tab of `/status` with its setup warnings (existing, f04/R8).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a folder outside the workspace holds a skill, a command and an agent in its `.claude` folder, then the menu, the skill listing and the agent types are recorded with that folder given by `--add-dir`, by `permissions.additionalDirectories` of the user's, the project's and the local file, in a trusted and in an untrusted workspace, and by `/add-dir` in a running shell; and with a name that the workspace has too. Further cases: a skill, a command and an agent of the project, of a plugin and of the user with a front matter of 65,537 bytes, and one with many YAML aliases, with the rows of `/status`. And a project agent and a project command whose file is a link to a share of this computer, in a trusted and in an untrusted workspace; when the harness cannot make such a share, the fixture says so and AC6 rests on the changelog. Verify: the new fixtures tests/fixtures/extensions/added-folder-contributions-print.json and tests/fixtures/extensions/added-folder-contributions-120x40.json exist and name the reference build, and `make docs-check` accepts them.
- [ ] AC2 Given an added folder from each of those sources, then its skills, commands and agents are offered as recorded, in print mode and in the shell, from its `.ryuzi` folder (ADR 0005). Verify: a test at AS1 for each source and one at AS2 for `/add-dir`.
- [ ] AC3 Given a folder that only an untrusted workspace's settings add, then nothing of it is offered in print mode (f09/R36). Verify: a test at AS1.
- [ ] AC4 Given the same name in the workspace, in the profile and in an added folder, then the one that the fixture shows wins. Verify: a test at AS1 for each pair.
- [ ] AC5 Given a file of a project, an added folder or a plugin whose front matter is over 64 KB or has more YAML aliases than the fixture allows, then it is not offered, `/status` names it as recorded, and the other files load. A user's own file follows the fixture. Verify: a test at AS1 for a skill, a command and an agent, and one at AS2 for the row of `/status`.
- [ ] AC6 Given a skill, a command or an agent file of the project, or the folder that holds it, that is a link to a network share, when the workspace is not trusted, then the link is read and never followed, the file is not offered, and no connection to the share is tried, in print mode and before the shell's trust question is answered. In a trusted workspace it loads. Verify: a unit test of the reader for both cases with a stand-in for the step that opens a file, which is asked for the share in the trusted workspace only, and a test at AS1 on Windows with a link to a share that does not exist.
- [ ] AC7 The ledger rows of R32, R45 and R73 cite the new fixtures and tests and lose the added folders, the two limits and the links to a network share from their gaps. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with two folders, observed through `system/init` and the request's listings. AS2 on conhost for the menu, `/add-dir` and `/status`.

## Edge cases to pin

- An added folder that is the profile folder or the workspace itself adds nothing twice.
- A link that leads to another link, to a mapped drive letter or to a device path is judged by where it ends, without opening it. `local` in `crates/ryuzi-engine/src/adapters/output/plugins/command_source.rs` has such a check, but it opens the path first.
- The live watch covers the added folder: a skill that is saved there shows without a restart, as recorded.

## Scope

Owns: skills/added-folders.
Touches shared: the discovery in `crates/ryuzi-engine/src/adapters/output/commands.rs` and `crates/ryuzi-engine/src/adapters/output/agents.rs`.
Out of scope: the instruction files of an added folder (f07/R7), its access rules (F09), and the other keys of an agent file (43).

## Open questions

None.
