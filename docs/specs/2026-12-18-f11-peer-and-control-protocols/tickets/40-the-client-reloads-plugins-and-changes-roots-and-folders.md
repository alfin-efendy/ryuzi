---
id: f11-peer-and-control-protocols/40
type: story
title: "The client reloads plugins and output styles and moves the Session to another folder"
status: draft
blocked_by: [02, 64]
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

# 40: The client reloads plugins and output styles and moves the Session to another folder

## Outcome

The client reloads plugins (`reload_plugins`) and output styles (`reload_output_styles`) and changes the working folder (`set_cwd`) over the control protocol. Demo path: write `set_cwd` with a trusted folder and read the reply and the next request.

## Why

Nothing records the three requests. The spec gives this row the request, its reply and its correlation and leaves the effect of each to its owner, and none of the three effects exists yet: `/reload-plugins` and `/output-style` are rows of the command table only, and `/cd` is not built. Ticket 64 holds the two requests of the row whose effect exists. Spec: f11-peer-and-control-protocols R49.

## Interfaces

Consumes (exists at this ticket's base):
- The reader of `control_request` lines (subtype, `request_id`, payload) and the single writer of `control_response` (`success` or `error`) that carries the request's `request_id` (from 02)
- `the reload of a stream-json run` (from 64)
- The reload of plugins that `/reload-plugins` runs, built by f10-extensions-and-hooks/40 (not at this base).
- The reload of output styles that `/output-style` uses, built by f10-extensions-and-hooks/42 (not at this base).
- The move of a Session to another working directory that `/cd` runs, built by f07-context-and-memory/13, and the switch to the new folder's permission rules and instructions, built by f07-context-and-memory/43 (neither at this base).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the three requests is recorded as the fixture tests/fixtures/protocols/stream-json-control-reload.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`: a stream-json client on piped stdin and stdout, the scripted mock Provider on loopback (`tools/mock-provider/README.md`), no sign-in and nothing read from the user's home. The cases are `reload_plugins` with a plugin added to the folder after the start, with `hold_on_cache_impact`, with `refuse_if_busy` while a Turn is held (the error code `reload_plugins_busy`) and with `add_plugins` (an absolute path; a relative path is refused); `register_repo_root` with `reload_plugins` `true`; `reload_output_styles` with a style file added after the start; and `set_cwd` (`path`, `trust_accepted`, `trusted_directory`) to a trusted folder, to a folder never trusted (the reply asks for trust with the folder's canonical path) and again with `trust_accepted` true. The `by` member of `set_cwd` concerns the vendor's sandbox and is not recorded. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `reload_plugins` and `reload_output_styles`, then the plugins and output styles are loaded again, the next request offers what was added, and each reply equals the recording. The same holds for `reload_plugins` `true` in `register_repo_root`. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `set_cwd`, then the Session moves to the folder as `/cd` moves it, a folder never trusted gets the recorded request for trust and moves only after the request with `trust_accepted` true and the same `trusted_directory`, and the reply equals the recording. Verify: a test at AS1 compares the fixture.
- [ ] AC4 The ledger row of R49 in `ledger.md` has the state `delivered`, names the new tests as proof and has no gap, `make docs-index` was run and its `index.md` is committed. Verify: read the row, and `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the request bodies and files after the run.

## Edge cases to pin

- The hooks and tool servers of the new folder follow with f07-context-and-memory/48. Until it is done, the gap of R49 says so.

## Scope

Owns: control/reload.
Touches shared: none.
Out of scope: `reload_skills` and `register_repo_root` (64), what a reload does to plugins and output styles (F10), the move of a Session by `/cd` (F07) and workspace trust (F09).

## Open questions

- This ticket waits for f10-extensions-and-hooks/40, f10-extensions-and-hooks/42, f07-context-and-memory/13 and f07-context-and-memory/43, whose commands the three requests run.
