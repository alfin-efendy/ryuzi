---
id: f07-context-and-memory/40
type: story
title: "The rules of the profile folder load, and an import before a comma loads"
status: ready-for-agent
blocked_by: []
covers: [R1, R2, R3]
areas: [context/user-rules]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 40: The rules of the profile folder load, and an import before a comma loads

## Outcome

Rules files in the `rules` folder of the profile reach the request, an import line whose path is followed by a comma or a period loads its file, and with `RYUZI_CONFIG_DIR` set nothing of `~/.ryuzi` is sent. Demo path: put a rule into `~/.ryuzi/rules/`, write `See @notes.md, please.` into the project's `AGENTS.md`, run `ryuzi -p` and read the instructions reminder.

## Why

Spec: f07-context-and-memory R1, R2, R3.

- **The user's rules.** The reference reads the folder `rules` of its profile folder as user sources (chunk-48dbct1s.js, `Bgn`; chunk-apeq4vjx.js, `rulesDir`). Ryuzi reads only `AGENTS.md` there (`load` in `crates/ryuzi-engine/src/adapters/output/instructions.rs`), and no recording holds a user's rule. 2.1.345 repaired such rules "being ignored when that folder has a link" that cannot be read.
- **A comma or a period.** 2.1.339 repaired imports of Markdown files "not loading when a comma or period follows". Ryuzi has the fault: `at_paths` in `crates/ryuzi-engine/src/domain/instructions.rs` takes every character up to the next white space into the path.
- **A moved profile.** Since 2.1.347 the instructions of `~/.claude` stop loading when `CLAUDE_CONFIG_DIR` is set. Ryuzi reads the user file from the profile folder only, but its walk from a Workspace below the home folder still takes `~/.ryuzi/AGENTS.md` and `~/.ryuzi/rules/` for files of a parent folder.

## Interfaces

Consumes (exists at this ticket's base):
- The instruction walk, the rules with and without `paths`, the import parser and the labels of the sources (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

The fixture's names map to Ryuzi's by ADR 0026 (as amended 2027-01-01) and ADR 0004: the profile's `CLAUDE.md` and `rules/` to `AGENTS.md` and `rules/` in Ryuzi's profile, and `CLAUDE_CONFIG_DIR` to `RYUZI_CONFIG_DIR`.

- [ ] AC1 Given the reference build 2.1.358 and the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when the cases below run in print mode, then the instructions reminder of each request is recorded as tests/fixtures/context/user-rules-and-import-punctuation-print.json. The cases are (a) a profile with its user file, a plain rule, a rule with `paths`, and a rule in a subfolder, with a `Read` that matches the `paths`; (b) the same folder with a link to a file that is gone and a link to a folder that is gone; (c) a project file with `@a.md,`, `@b.md.`, `@c.txt,`, `@d.md;` and `(@e.md)`, where every target exists; (d) a Workspace below the home folder, which holds a `.claude` folder with a user file and a rule, run with the profile in another folder. Verify: manual: the fixture exists, names the build, and `make docs-check` accepts it.
- [ ] AC2 Given case (a), when Ryuzi runs it, then the user's rules are sent with the recorded label, place and order, and the rule with `paths` follows the matching `Read` only. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given case (b), then every rule that can be read is sent, and the links change nothing else. Verify: the same test.
- [ ] AC4 Given case (c), then each import loads or is dropped as recorded, and the importing file is sent unchanged. Verify: the same test, and a unit test of the parser for the five forms.
- [ ] AC5 Given case (d), then nothing of the home folder's `.ryuzi` is in the request. Verify: the same test.
- [ ] AC6 Given the new tests, when the ledger is updated, then the rows of R1, R2 and R3 in `ledger.md` have the state `delivered` with them as proof and no gap. Verify: `make docs-index` and `make docs-check` pass.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025).

## Edge cases to pin

- `RYUZI_DISABLE_AGENTS_MDS` and safe mode leave out the user's rules with every other source.
- A Workspace below the home folder reaches the profile's folder twice, as the profile and in the walk. Each file is sent once, as a user source.
- An import in a user's rule loads without the external-imports approval, as one in the user file does (ADR 0043).

## Scope

Owns: context/user-rules.
Touches shared: the instruction walk (02 changes its rule for links, 05 its excludes).
Out of scope: imports that go through a link (02), `claudeMdExcludes` (05), and the `@agent` mention before a period (F03).

## Open questions

None.
