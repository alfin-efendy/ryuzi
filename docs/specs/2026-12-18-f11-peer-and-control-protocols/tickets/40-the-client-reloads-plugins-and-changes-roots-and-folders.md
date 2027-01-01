---
id: f11-peer-and-control-protocols/40
type: story
title: "The client reloads plugins and changes roots and folders"
status: draft
blocked_by: [02]
covers: [R49]
areas: [control/reload]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 40: The client reloads plugins and changes roots and folders

## Outcome

The client reloads plugins (`reload_plugins`), skills (`reload_skills`) and output styles (`reload_output_styles`), adds a working root (`register_repo_root`) and changes the working folder (`set_cwd`) over the control protocol. Demo path: write `reload_skills`, then `register_repo_root` with a subfolder of the workspace, and read the replies.

## Why

Nothing records the reload, root and folder requests. The spec gives this row the request, its reply and its correlation and leaves the effect of each to its owner. Three of the five effects do not exist yet: `/reload-plugins` and `/output-style` are rows of the command table only, and `/cd` is not built. Spec: f11-peer-and-control-protocols R49.

## Interfaces

Consumes (exists at this ticket's base):
- The reader of `control_request` lines and the single writer of `control_response`, one reply per request and correlated by `request_id` (from 02).
- The shell's skill reload and `/add-dir` (existing).
- The reload of plugins that `/reload-plugins` runs, built by f10-extensions-and-hooks/40 (not at this base).
- The reload of output styles that `/output-style` uses, built by f10-extensions-and-hooks/42 (not at this base).
- The move of a Session to another working directory that `/cd` runs, built by f07-context-and-memory/13, and the switch to the new folder's permission rules and instructions, built by f07-context-and-memory/43 (neither at this base).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the five requests is recorded as the fixture tests/fixtures/protocols/stream-json-control-reload.json, through the comparator probe harness of `stock/TASK-HEADER.md`: a scripted stream-json client on piped stdin and stdout, the scripted mock Provider on loopback (`tools/mock-provider/README.md`), no sign-in and nothing read from the user's home. The cases are `reload_plugins` with a plugin added to the folder after the start, with `hold_on_cache_impact`, with `refuse_if_busy` while a Turn is held (the error code `reload_plugins_busy`) and with `add_plugins` (an absolute path; a relative path is refused); `reload_skills` with a skill added after the start; `reload_output_styles` with a style file added after the start; `register_repo_root` (`directory`, `reload_claude_md`, `reload_plugins`, `reload_skills`) with a strict subfolder of the working folder, with a subfolder of an `--add-dir` folder, with the same folder twice (the second is denied with an error) and with a folder outside both; `set_cwd` (`path`, `trust_accepted`, `trusted_directory`) to a trusted folder, to a folder never trusted (the reply asks for trust with the folder's canonical path) and again with `trust_accepted` true. The `by` member of `set_cwd` concerns the vendor's sandbox and is not recorded. The raw capture stays outside the repository; the fixture names its evidence ID and lists in `coverage` what it does not cover. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `reload_plugins`, `reload_skills` and `reload_output_styles`, then the plugins, skills and output styles are loaded again, the next request offers what was added, and each reply equals the recording. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `register_repo_root`, then a folder that is a strict subfolder of the working folder or of an `--add-dir` folder is added as a working root and the reply carries its resolved absolute path; a duplicate or a folder outside is denied as recorded. `reload_claude_md` keeps its name (ADR 0037) and reloads the instruction files that Ryuzi reads from `AGENTS.md` (ADR 0026). Verify: a test at AS1 compares the fixture.
- [ ] AC4 Given `set_cwd`, then the Session moves to the folder as `/cd` moves it, a folder never trusted gets the recorded request for trust and moves only after the request with `trust_accepted` true and the same `trusted_directory`, and the reply equals the recording. Verify: a test at AS1 compares the fixture.
- [ ] AC5 The ledger row of R49 in `ledger.md` has the state `delivered`, names the new tests as proof and has no gap, `make docs-index` was run and its `index.md` is committed. Verify: read the row, and `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the request bodies and files after the run.

## Scope

Owns: control/reload.
Touches shared: none.
Out of scope: what a reload does to plugins, skills and output styles (F10), the move of a Session by `/cd` (F07) and workspace trust (F09).

## Open questions

- 40 cannot be built before f10-extensions-and-hooks/40, f10-extensions-and-hooks/42, f07-context-and-memory/13 and f07-context-and-memory/43 are done, because AC2 and AC4 call what those tickets build. Without 43 a Session that `set_cwd` moves would keep the old folder's permission rules. The hooks and tool servers of the new folder follow with f07-context-and-memory/48. They are tickets of other specs, so the edge is not stored. The question is the order or a split of the ticket; it is open until the owner answers.
