---
id: f08-actions-and-tools/12
type: story
title: "The LSP tool answers once a language server has connected"
status: ready-for-agent
blocked_by: []
covers: [R17]
areas: [tools/lsp]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: The LSP tool answers once a language server has connected

## Outcome

Once an enabled plugin has given a language server that has not failed, the LSP tool is announced as a deferred tool and answers its nine operations. The operations are `goToDefinition`, `findReferences`, `hover`, `documentSymbol`, `workspaceSymbol`, `goToImplementation`, `prepareCallHierarchy`, `incomingCalls` and `outgoingCalls`. Demo path: in a print run with a plugin folder whose `.lsp.json` names a test language server, load the tool with `ToolSearch`, call each operation and compare each result with its recording.

## Why

Nothing records the LSP tool, and Ryuzi has none. The reference takes its language servers only from enabled plugins (`.lsp.json` or the manifest's `lspServers`), so this ticket also starts them. Spec: f08-actions-and-tools R17.

## Interfaces

Consumes (exists at this ticket's base):
- Plugin folders given with `--plugin-dir`, read by the plugin reader (existing).
- The deferred-tool announcement and the loading through `ToolSearch` of ADR 0058 (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's LSP tool is recorded as fixtures with the harness of `stock/TASK-HEADER.md`. The cases use a plugin folder given with `--plugin-dir` and a stub language server written for the recording: (a) no plugin, (b) a plugin whose `.lsp.json` is valid, (c) a plugin whose `.lsp.json` lacks `command` or has an empty `extensionToLanguage`, (d) each of the nine operations answered by the stub, and one answered with no result, (e) a file that does not exist, a path that is a folder, a file outside the working directories, a file whose extension no server maps, a file over 10 MB, a file in the profile's own folders such as the Session's scratch folder, and a request that the stub fails. A case that starts the stub is written and, if the harness's command sandbox cannot start it, listed under the heading "To be run outside the sandbox" that `stock/TASK-HEADER.md` asks for. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given case (b), then the announcement of deferred tools names LSP, and `ToolSearch` with `select:LSP` returns a definition whose input keys, their JSON types and the nine `operation` values equal the recording. Given cases (a) and (c), then LSP is neither announced nor found. The descriptions in the definition are Ryuzi's own wording (ADR 0025, ADR 0079). Verify: a test at the print seam compares the fixtures.
- [ ] AC3 Given a started stub server and each of the nine operations, then the tool result equals the recording, including the answer for an empty result. The heading, count, file, line, name and kind parts of a result are compared word for word, and a text that names the product names Ryuzi (ADR 0003). Verify: a test at the print seam compares the fixtures, with a stub language server in the test.
- [ ] AC4 Given each call of case (e), then the Model gets the recorded error result, and the file outside the working directories is decided as a Read of that file is. Verify: a test at the print seam compares the fixtures.
- [ ] AC5 The ledger row of R17 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk. The test's stub language server is a small program that speaks the protocol over standard input and output.

## Edge cases to pin

- The reference counts a server as connected when its entry exists and has not failed, and it starts the server when a call needs it. By that reading, case (b) announces the tool before any server process runs. The recording of case (b) decides.
- A file over 10 MB is refused with "File too large for LSP analysis", and a file in the reference's own folders with "Language servers don't open files in Claude's own folders" (`chunk-706v46py.js`). Ryuzi's own folder takes its place.
- `ENABLE_LSP_TOOL` is in the reference's variable registry, but no code of build 2.1.337 reads it: its name occurs once in all modules, in `chunk-gw03y702.js`. Ryuzi reads nothing for it.

## Scope

Owns: tools/lsp. That includes the manager that starts the language servers and speaks the protocol to them, and the reading of `.lsp.json` and of the manifest's `lspServers` from enabled plugins as far as starting a server needs: `command`, `args`, `extensionToLanguage`, `env`, `startupTimeout` and `requestTimeout`.
Touches shared: the tool registry (one entry), the plugin reader (`.lsp.json` and `lspServers`), the deferred-tool announcement.
Out of scope: the other members of a plugin manifest and the rest of the `lspServers` schema (`socket`, `initializationOptions`, `settings`, `workspaceFolder`, restart, `diagnostics`), which are f10-extensions-and-hooks/28's. Also out of scope: installing a plugin, the diagnostics a server pushes after an edit, and the gate for remote sessions.

## Hints (may be stale)

Ryuzi's plugin reader is `crates/ryuzi-engine/src/adapters/output/plugins.rs`. The reference's tool is in `chunk-706v46py.js` (schema, result formats, `validateInput`, `isEnabled`). Its manager is in `chunk-apeq4vjx.js` (`hasEverConnected`, `A0o` for the plugin servers, `B0o` for one server). The config schema is `twr` in `chunk-w5hzhzjk.js`.

## Open questions

None.
