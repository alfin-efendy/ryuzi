---
id: f01-cli-and-print/27
type: story
title: "Print writes ui_invalidate first in simple mode"
status: ready-for-agent
blocked_by: [22]
covers: [R38]
areas: [stream/extension-records]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 27: Print writes ui_invalidate first in simple mode

## Outcome

A script sees `system/ui_invalidate` with event `ui.render` before `system/init` in a local print run in simple mode. Demo path: set `RYUZI_SIMPLE=1` (ADR 0004) and run `ryuzi -p "Reply with one line." --output-format stream-json --verbose`. Compare the first stdout record with the recording.

## Why

The replay from ticket 22 skips the first record in `sync-simple` even though no plugin UI host took part (R38, D39).

## Interfaces

Consumes the existing print record writer, simple mode setting and plugin startup replay. Produces the local `system/ui_invalidate` record on stdout.

## Acceptance criteria

- [ ] AC1 Record each case below twice before changing Ryuzi. Save the agreed observations in tests/fixtures/print/stream-json-ui-invalidate.json using the fields of `tests/fixtures/print/stream-json-plugin-install.json`. Compare the runs through EOF for stdout order, stderr and exit status. Compare the count and position of each `system/ui_invalidate` relative to `system/init` and each `result`. Compare every key in order, its type and value, and omissions. Check for `type: system`, `subtype: ui_invalidate` and `event: ui.render`. Assert absence in json, text and the controls outside simple mode. Mask `uuid` as `{uuid}`, `session_id` as `{sessionId}` and `written_at` as `{isoTime}` after checking the UUID v4, the Session id against init and the UTC timestamp to milliseconds. Verify: check both captures of each case against the fixture and its coverage.
- [ ] AC2 Local print writes the record only under the conditions and at the positions AC1 records. Replay every case in `apps/cli/tests/stream_json.rs` with `RYUZI_SIMPLE` in place of `CLAUDE_CODE_SIMPLE` and `RYUZI_SYNC_PLUGIN_INSTALL` for its counterpart. Match the first record before `system/init`, including all six fields, with the same checks and masks as AC1. Match the recorded count across both Turns. Assert no extra records, no unrecorded optional keys and no `ui_invalidate` in json, text or the controls outside simple mode. Verify: run `./tools/test/test.ps1 --test stream_json`.
- [ ] AC3 Remove the skip in `assert_plugin_install_launch` used by `plugin_install_records_as_recorded`. The `sync-simple` replay compares every record from the first, including the complete `system/ui_invalidate` record. Verify: run `./tools/test/test.ps1 --test stream_json plugin_install_records_as_recorded`.
- [ ] AC4 Keep R38 `partial` in `../ledger.md`. Add the new fixture and replay test as proof and close the local gap for the cases compared. Ryuzi refuses `--bare`, so full replay of `sync-bare` and `bare` still waits for f10-extensions-and-hooks R75. Keep all other gaps and dependencies listed in R38. Verify: compare R38 with its previous text and run `make docs-index` and `make docs-check`.

## Test seam

Use AS1 with a fresh profile per process, an empty plugin registry, no marketplace, no UI host and the loopback mock Provider. This ticket records the comparator. Follow the stock probe harness in `TASK-HEADER.md` for Claude Code 2.1.337 (pin `22c67de30d21ccd5`). Use a dummy key and no sign-in. Keep raw captures outside the repository. Report the case file, command and build pin.

Keep the evidence ID, build, conditions, argv, environment, input, mock reply, expected output, normalizations and coverage. Capture stdout and stderr separately. Keep every stdout record kind in order and the full invalidation records.

## Edge cases to pin

Use the demo arguments with `CLAUDE_CODE_SIMPLE=1` and `CLAUDE_CODE_SYNC_PLUGIN_INSTALL` unset unless specified.

- Record the argument prompt to isolate simple mode from synchronous installation. Repeat with `CLAUDE_CODE_SYNC_PLUGIN_INSTALL=1` to match `sync-simple`.
- Check `true`, `yes` and `on` as the other truthy spellings of `CLAUDE_CODE_SIMPLE`. Use that variable unset and `0` as controls for absence.
- Change only the output format to `--output-format json` and then `--output-format text`. Check the complete output for absence of the record in both formats.
- Replace the argument prompt with `--input-format stream-json` and a user record on stdin. Send a second user record after the first `result` in the same process, then close stdin. Record when the first invalidation appears and whether it recurs. Repeat without simple mode to check that streamed input alone adds none.

## Scope

Owns the local startup record and its comparison under R38. Retain the existing waits for elicitation (f11-peer-and-control-protocols/13) and side questions (f11-peer-and-control-protocols/02 and f11-peer-and-control-protocols/41). Peer delivery waits for f12-background-and-delegated-work/10 and the scheduled prompt comparison for f12-background-and-delegated-work/33 and f12-background-and-delegated-work/34.

Out of scope: every other `ui_*` record (R39, D36), `--bare` itself and the optional members `prompts_screened`, `unhooked` and `instances` absent from the recorded startup. Do not add a host or a plugin to cause a write.

## Hints (may be stale)

- In chunk-71qygjwr.js `Ie(process.env.CLAUDE_CODE_SIMPLE)||Wkn("--bare")` selects simple mode. In chunk-az1p3t6g.js `String(n).toLowerCase().trim()` precedes `["1","true","yes","on"].includes(e)`.
- In chunk-jweyq8hm.js `if(!o.sdkUrl)return new pdt` selects local I/O. In chunk-f1f52pf1.js `isRemoteTransport(){return!1}`, `persistsOutboundFrames=!1` and `get isHostedWorker(){return!1}` give a local channel without redaction or Session writers (`sessionWriters(){return}`). See `e.hostedWorker||pc()&&e.transportPersists!==!1` in chunk-wq4xtgxt.js.
- In chunk-jweyq8hm.js `Wj` takes `isPushActive:s`. The caller sets `let au=!0` and supplies `isPushActive:()=>au` until teardown. The gate is `s()&&o==="stream-json"&&oBe(e.uiSurfaceChannel())&&(!e.isRemoteTransport()||ZC.list().length>0)`. In chunk-bha95nxm.js `l()&&T0r(e)&&(!e.isRemoteTransport||rBe(e.sessionWriters))` accepts the local channel under the default flags. The local branch checks `!e.redactsWhatItPersists&&(!e.isRemoteTransport`. Neither check requires an attached client locally.
- In chunk-carwg16s.js `lDr=()=>pe()&&r.CLAUDE_CODE_SYNC_PLUGIN_INSTALL&&!to()` is false in simple mode even with synchronous installation enabled. In chunk-byewpw7x.js `let V=lDr()` and `if(V)return;await H?.promise;let f=e.loadPluginHooks(n,C)` let background registration proceed.
- In chunk-w2akvcxj.js `if(to()&&!s?.explicitlyRequested)return t[e]` selects `hooks:!0`. In chunk-a29wq4ba.js `return!Sm()&&(!o||$1()!==null)` makes `J7()` false here. With no managed plugins, `if(er("hooks")&&!J7())` in chunk-apeq4vjx.js lets SessionStart return before the usual `await Cbn("load_plugin_hooks",()=>H9(z))`. Print awaits `Ite` and its `sessionStartHooksPromise` in chunk-jweyq8hm.js. The early return lets the print listener see a render change that an ordinary launch can miss. Use the recordings for the order.
- In chunk-apeq4vjx.js `H9` calls `kti` to load hook modules. Through `Mmi` and `await X5e(e,o,A)`, registration reaches `J1e()||zn.length!==0||Ln.length!==0)D3()`. When built-ins first become live, `J1e()` can trigger this even with an empty registry. The call `function D3(){if(cLn()` bumps the render version via `cLn=()=>V3o()` in chunk-nn93vybg.js. Its `ASc` subscriber compares versions. In chunk-19h2agpx.js `ASc((h)=>e(void 0,h))` forwards the change without instances.
- In chunk-jweyq8hm.js `p5e.onInvalidate` calls `be.stale(sr)`. With no pending draws, `le(Ze,new Set)` reaches `notify` and writes `subtype:"ui_invalidate",event:"ui.render"` through `zs`. A later change can notify again. In chunk-ct0ywn12.js the schema has `subtype:x("ui_invalidate"),event:x("ui.render")`. The writer checks `Z9i()` for prompt screening, `g===!0&&e.isRemoteTransport()` for unhooked surfaces and `De!==void 0` for instances.

## Open questions

None.
