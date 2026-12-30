# Verification: F01 CLI and print

The second agent's check of the draft (R10 of the docs-restructure-parity-audit spec), on 2026-12-18. The agent started with a fresh context and read only this folder, the reference (the `modules/` folder of the reference build 2.1.337, searched, never run) and the code of the repository, before it read the first author's report.

## Method

- Every reference evidence quote of `spec.md` and `research/surface.md` (161 distinct quotes) was searched as fixed text in the chunk it names.
- Every proof of `ledger.md` was looked up: each `apps/cli/tests/<file>.rs::<function>` as a `fn` in that file, and each fixture path as a file of `tests/fixtures/`.
- The rows below were then read one by one against the reference and the code.

## Rows checked

24 requirement rows, and the env-var part of the surface list.

| Row | Checked against | Result |
|---|---|---|
| R1 | `tests/fixtures/cli/root-help.json`: 315 stdout lines, 66 option rows | matches |
| R3 | `apps/cli/src/adapters/input/cli/hidden.rs`: `help` is only a command word; no `help` subcommand | matches |
| R4 | `chunk-ht86dyvc.js` | mismatch 1 |
| R5 | `chunk-ht86dyvc.js`, `chunk-4kzdaxvx.js` | mismatch 2 |
| R6 | `chunk-ht86dyvc.js` | mismatch 3 |
| R11 | `chunk-sk23fbq3.js`: `process.exit(0)`, `process.exit(1)` | matches |
| R13 | `chunk-jweyq8hm.js`: both input messages; the ledger's four tests exist in `apps/cli/tests/print.rs` | matches |
| R16 | `chunk-gaks3nmw.js`: the 3-second warning; `apps/cli/src/` and `crates/ryuzi-engine/src/` has no such warning | matches |
| R17 | `chunk-gw03y702.js` registry: `TMP` is registered beside `TEMP` | mismatch 4 |
| R19 | `tests/fixtures/print/json-result.json`: 26 top-level keys in the template | matches |
| R20 | `chunk-jweyq8hm.js`: the stream-json check of `--verbose` | matches |
| R21 | `chunk-ct0ywn12.js`: the four error subtypes; `apps/cli/src/` and `crates/ryuzi-engine/src/` writes `success`, `error_during_execution`, `error_max_turns`, `error_max_budget_usd` | matches |
| R22 | `apps/cli/src/` and `crates/ryuzi-engine/src/`: `--json-schema` appears in help only | matches |
| R24 | `apps/cli/tests/print.rs`: `--include-partial-messages` ends in `ryuzi: unsupported invocation` | matches |
| R26 | `apps/cli/tests/print/hooks.rs::print_hook_marker_with_and_without_option`; `apps/cli/src/` and `crates/ryuzi-engine/src/` writes no `stop_hook_summary` | matches |
| R29 | `apps/cli/src/adapters/input/print/records.rs`: `api_error` is a key of the assistant record, not a `system/api_error` record | matches |
| R31 | `apps/cli/tests/print/stop.rs::a_system_message_is_shown` expects `informational`; `apps/cli/src/` and `crates/ryuzi-engine/src/` writes no `status` or `notification` system record | matches |
| R33 | `apps/cli/tests/print/pre_tool.rs::mcp_hook_ask_matches_bash` compares `permission_denied` records | matches |
| R45 | `chunk-gw03y702.js` registry and the debug logger's start-up check | mismatch 5 |
| R46 | `apps/cli/src/` and `crates/ryuzi-engine/src/`: no debug writer | matches |
| R47 | `chunk-q28p4etq.js`: `allowedTools:["Read","Grep","Glob"]`; `crates/ryuzi-engine/src/domain/command.rs` and the composer | mismatch 6 |
| R50 | `chunk-apeq4vjx.js`: `/version` with `isEnabled:()=>!1` | matches |
| Current state | `apps/cli/src/` and `crates/ryuzi-engine/src/` record writers | mismatch 7 |
| D2 | the root spec's item form table after its amendment (product-parity/D45) | mismatch 8 |

## Mismatches and fixes

1. **R4 evidence.** The quote `.version('${{ISSUES_EXPLAINER:` is not in the chunk: the reference writes a backtick, not `'`. Fixed: the quote is now `"-v, --version","Output the version number"`, from the same `.version(` call, in `spec.md` and in the surface row.
2. **R5 evidence.** Same quote as R4. Fixed: `chunk-4kzdaxvx.js: "DD_SOURCEMAP_GROUP:"win32"}.GIT_SHA?["`, where the commit line is built only when the build has a commit.
3. **R6 evidence.** The quote `Y('unknown option '${e}'${s}')` is not in the chunk (backticks again). Fixed: `unknown option '${e}'${s}`, as the surface row already had it.
4. **`TMP` missing from the surface list.** R17 names `TMP` in its order, and the registry has `TMP:()=>KA`. Fixed: a `TMP` env-var row owned by R17.
5. **`DEBUG_SDK` missing from the surface list.** The debug logger turns on debug mode for `DEBUG` or `DEBUG_SDK` (`this.debugFromLaunch=Ie(e.env.DEBUG)||Ie(e.env.DEBUG_SDK)||...`). Fixed: a `DEBUG_SDK` env-var row owned by R45. The completeness count goes from 14 to 16 names, and "Not reached" names the other candidate names that were read and left to their families.
6. **R47 gap.** The ledger said Ryuzi lists `/debug` without running it. Ryuzi's command list (`crates/ryuzi-engine/src/domain/command.rs`) has no `debug`, and the composer filters the bundled skill rows of the discovery fixtures out. Fixed: the gap says Ryuzi neither lists nor runs it, and that the discovery fixtures list it only as a bundled skill row.
7. **Current state count.** "11 of the 82 `system` record subtypes" lists 12 (nine named and the three hook records). Fixed: 12.
8. **D2 and the ownership rule.** They did not name the form of a subcommand's option that the root spec now sets. Fixed: D2 and "Ownership in this family" cite product-parity/D45, and D11 cites product-parity/D46.

No row changed its scope or its owner.
