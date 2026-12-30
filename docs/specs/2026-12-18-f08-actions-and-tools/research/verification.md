# Verification: F08 Actions and tools

The second agent's check of the draft (R10 of the docs-restructure-parity-audit spec), on 2026-12-18. The agent started with a fresh context and read only this folder, the reference (the `modules/` folder of the reference build 2.1.337, searched, never run) and the code of the repository. It merged the integration tip first, which holds the amended root spec (product-parity/D45, D46), and applied the run's ownership rules of 2026-12-18.

## Method

- Every reference evidence quote of `spec.md` and `research/surface.md` was searched as fixed text in the chunk it names: 56 quotes in `spec.md` and 264 in the surface list after the fixes, none missing (280 after the review round below).
- Every proof of `ledger.md` was looked up: each `<file>.rs::<function>` as a `fn` in that file, and each fixture path as a file of `tests/fixtures/`. All exist.
- The gate of each tool the family keeps was traced: the tool's `isEnabled` in its chunk, followed through the chunks' imports to the variable, setting or feature flag it reads. A feature flag is read through the flag client in `chunk-48dbct1s.js`, whose `getEnvironmentOverrides()` returns `null` and whose `readConfigOverrides()` returns nothing in this build, so a flag that defaults off can be turned on only by the vendor's service.
- The tool lists that the recordings hold were compared with the gates: the default print run offers `Agent Bash Edit Glob Grep ListAgents Read ReportFindings ScheduleWakeup Skill ToolSearch Workflow DeferredToolPlaceholder Write` up front (`tests/fixtures/background/subagent-offer-print.json`), and the deferred-tool lists of 79 recorded requests name CronCreate, CronDelete, CronList, EnterPlanMode, EnterWorktree, ExitPlanMode, ExitWorktree, Monitor, NotebookEdit, SendMessage, TaskStop, TodoWrite, WebFetch and WebSearch, and in some runs the task tools.
- The rows below were then read one by one against the reference and the code.

## Rows checked

30 requirement rows of the draft, the current state and the ownership rules.

| Row (draft id) | Checked against | Result |
|---|---|---|
| R1 | the four ledger tests in `apps/cli/tests/tool_loop.rs` and `apps/cli/src/adapters/input/tui/tests.rs` | matches |
| R2 | `chunk-gesrh5jd.js`: `BASH_MAX_TIMEOUT_MS` raises the maximum, never below the default | matches |
| R3 | `chunk-w5hzhzjk.js`: `bashOutputMaxChars` "values clamp to 4000-128000" | mismatch 1 |
| R10 | `chunk-38kgbnz8.js`: `isEnabled(){return!0}`; `chunk-cw4tx8gp.js`: "To use ${wt}, set CLAUDE_CODE_USE_POWERSHELL_TOOL=1" | matches |
| R11 | `crates/ryuzi-engine/src/application/tools/specs.rs`: Read's schema has `file_path`, `offset`, `limit`, `allow_large` and no `pages` | matches |
| R15 | the surface list: 15 Grep keys | matches |
| R17 | `chunk-706v46py.js`: `isEnabled(){return Wjt()}`, where `Wjt` is the language server manager's `hasEverConnected` | mismatch 2 |
| R18 | `chunk-apeq4vjx.js`: `isEnabled(){return!r.CLAUDE_CODE_DISABLE_WEB_FETCH&&On(Qze)}`; WebFetch in the recorded deferred lists | matches |
| R19 | WebSearch in the recorded deferred lists | matches |
| R20 | `chunk-8a0csnnw.js`: `isEnabled(){return o3()}`; `chunk-reem340j.js` sets `CLAUDE_CODE_QUESTION_PREVIEW_FORMAT` from the SDK's `askUserQuestion.previewFormat` | matches; boundary item |
| R21 | `chunk-706v46py.js`: `isEnabled(){return!bQ()&&dwe()}`; `bQ` in `chunk-jr9323wy.js` is false only when `CLAUDE_CODE_ENABLE_TASKS` is false; `dwe` in `chunk-apeq4vjx.js` reads the Model and `CLAUDE_CODE_ENABLE_TODO_TOOLS` | mismatch 3 |
| R22 | the DeferredToolPlaceholder in the recorded `toolDefinitions` | matches |
| R26 | EnterPlanMode and ExitPlanMode in the recorded deferred lists of the terminal runs | matches |
| R29 | `chunk-w5hzhzjk.js`: `permissionModes:()=>cv.filter(...)` sits in the `autoMode` group descriptor beside `buildGate` and `shape` | mismatch 4 |
| R44 | `chunk-apeq4vjx.js`: `/diff` describes itself as "Toggle the diff panel…" or "View uncommitted changes…" | matches |
| R45 | the F06 draft lists `fileCheckpointingEnabled` and both checkpoint variables | matches; boundary item |
| R47 | `chunk-apeq4vjx.js`: `/sandbox`'s description is built from the sandbox state | matches |
| R50 | `chunk-wvbg23tp.js`: `isEnabled(){return!0}` | matches |
| R51 | ReportFindings in the recorded `toolDefinitions` | matches |
| R52 to R58 | the run's ownership rules: the tools of background tasks, scheduling, worktrees, teams and workflows | mismatch 5 |
| R59 | `chunk-706v46py.js`, `chunk-epp9py4g.js`, `chunk-wa3pvff1.js` | mismatch 6 |
| R60 | `chunk-1pyk47mw.js` and `chunk-58v1tqfe.js`: EndConversation needs the flag `tengu_umber_kestrel`, default off | mismatch 7 |
| R61 | `chunk-706v46py.js`: WrapUp needs the flag `tengu_merry_thunder`, default off, and a host launch option | mismatch 7 |
| R62 | `chunk-ar95wx5w.js` → `chunk-kcb2gja9.js` → `chunk-8ffzbhbv.js`, `chunk-8wnzpmd9.js` | mismatch 8 |
| R63 | `chunk-p7298pm7.js`: the goal tools need `tengu_propose_goal`, default off; `chunk-d8004y77.js` reads `CLAUDE_CODE_GOAL_CHECKIN_MINUTES` for `/goal` | mismatch 7 |
| R64 | the run's ownership rules: the MCP resource tools | mismatch 9 |
| R65 | `chunk-5gpk7yzd.js`: propose_skills needs `CLAUDE_CODE_REMOTE_ENVIRONMENT_TYPE` or a diskless host launch | mismatch 10 |
| R66 to R71 | the run's ownership rules: the hosted tools | mismatch 10 |
| Current state | `crates/ryuzi-engine/src/application/tools.rs` and `crates/ryuzi-engine/src/application/tools/` | mismatch 11 |
| D2, D6 | the run's ownership rules of 2026-12-18 | mismatch 12 |

## Gates of the tools F08 keeps

| Tool | Gate in the reference | Reachable by a user or script | Row |
|---|---|---|---|
| Bash, Read, Edit, Write, Glob, Grep, NotebookEdit, ToolSearch, DeferredToolPlaceholder | always on, or recorded on in the default runs | yes | R1 to R25 |
| WebFetch, WebSearch | recorded on; `CLAUDE_CODE_DISABLE_WEB_FETCH` turns WebFetch off | yes | R18, R19 |
| AskUserQuestion, EnterPlanMode, ExitPlanMode | recorded on in the terminal runs | yes | R20, R26 |
| PowerShell | `CLAUDE_CODE_USE_POWERSHELL_TOOL` | yes | R10 |
| LSP | a language server has connected | yes | R17 |
| TodoWrite | `CLAUDE_CODE_ENABLE_TASKS` false, and the Model or `CLAUDE_CODE_ENABLE_TODO_TOOLS`; recorded on in two runs | yes | R21 |
| GitStatusCheck | `CLAUDE_CODE_AUTO_MODE_GIT_STATUS_TOOL_CALL` or the auto mode setting | yes | R32 (deferred) |
| StructuredOutput | always on; offered for `--json-schema` | yes | R50 |
| ReportFindings | recorded on in the default print run | yes | R51 |
| SendUserMessage | brief mode, or `CLAUDE_CODE_PEWTER_OWL_TOOL` | yes | R52 |
| SendUserFile | `CLAUDE_CODE_ATTACHMENTS_BY_PATH` skips the first-party checks; the flag `tengu_send_user_file` defaults on | yes | R52 |
| REPL | REPL mode, opted into at start-up when `CLAUDE_CODE_EXPERIMENTAL_CODE_MODE` is set | yes | R53 |
| EndConversation | flag `tengu_umber_kestrel`, default off | no | R55, withdrawn |
| WrapUp | flag `tengu_merry_thunder`, default off, and a host launch option | no | R55, withdrawn |
| SetGoal, GetGoal, PauseGoal | flag `tengu_propose_goal`, default off | no | R55, withdrawn |

## Mismatches and fixes

1. **R3 limit.** The reference clamps the output limit to 4000 to 128000 characters. Fixed: R3 says so.
2. **R17 gate.** The LSP tool is enabled once a language server has connected; `ENABLE_LSP_TOOL` is read nowhere outside the variable registry. Fixed: R17 names the connected language server. `ENABLE_LSP_TOOL` stays a surface row of R17.
3. **R21 gate.** TodoWrite is offered only in place of the task tools, when `CLAUDE_CODE_ENABLE_TASKS` is false. Fixed: R21 names it; the variable itself stays with F12, which owns the task tools.
4. **`permissionModes` is not a settings key.** It is the list of modes in the `autoMode` group descriptor of the settings schema. Fixed: its surface row moves from R29 to R32 (auto mode, deferred), and the completeness statement says why.
5. **Background, scheduling, worktree, team and workflow tools.** The draft kept ScheduleWakeup, CronCreate, CronDelete, CronList, Monitor, EnterWorktree, ExitWorktree, Workflow, ListAgents, SendMessage, SendFile, SubagentHandback, Yield and Poll in F08 by the root spec's tool rule. Under the run's ownership rules F12's column names their subject specifically. Fixed: rows R52 to R58 and their 14 tools, 32 input keys and `CLAUDE_CODE_DISABLE_CRON` leave F08 (D2). The Monitor tool's permission prompt stays in F08 as the new R54, because F08 owns the permission prompts of every tool.
6. **R59 split.** PushNotification's flag `tengu_kairos_push_notifications` defaults on only when `CLAUDE_CODE_REMOTE` is set and the entry point is a remote one: it is a tool of a remotely owned Session. Fixed: PushNotification and its two keys leave F08 for F14 (D6); SendUserMessage and SendUserFile stay as the new R52, with their gates, and `CLAUDE_CODE_PEWTER_OWL_TOOL` is added to the surface list.
7. **Tools no user or script can turn on.** EndConversation, WrapUp and the three goal tools are enabled only by vendor flags that default off. Fixed: one withdrawn row, R55, `not-copied: not applicable` under product-parity/D23 and D46 (D13). `CLAUDE_CODE_GOAL_CHECKIN_MINUTES` is read by `/goal`, not by the tools, and the F05 draft lists it; it leaves this surface list.
8. **R62 gate.** The REPL tool is enabled by REPL mode, which the start-up opt-in turns on when `CLAUDE_CODE_EXPERIMENTAL_CODE_MODE` is set; `CLAUDE_CODE_REPL` is read nowhere outside the registry. Fixed: the new R53 names the opt-in, and `CLAUDE_CODE_EXPERIMENTAL_CODE_MODE` is added to the surface list.
9. **MCP resource and refresh tools.** ListMcpResourcesTool, ReadMcpResourceTool, ReadMcpResourceDirTool, RefreshMcpTools, WaitForMcpServers and ReadWidgetContext are tools of the MCP client, F11's subject. Fixed: R64, its six tools, seven keys and `CLAUDE_CODE_ENABLE_REFRESH_MCP_TOOLS` leave F08 (D2).
10. **Hosted tools.** R66 to R71 (36 tools and the eight `CLAUDE_CODE_ARTIFACT_*` variables) are tools of the vendor's hosted services, F14's subject. propose_skills is enabled only in a vendor-hosted environment (`CLAUDE_CODE_REMOTE_ENVIRONMENT_TYPE`, a remote cowork entry point or a diskless host launch). Fixed: these rows and items leave F08 (D6).
11. **Current state.** The list of tools Ryuzi lacks named tools that are no longer F08's. Fixed: it names the F08 tools Ryuzi lacks. The code check found what the draft said: Ryuzi offers the 13 tools named, Read without `pages` and Bash without `dangerouslyDisableSandbox`.
12. **D2 and D6, the approaches and the ownership paragraph** followed the root spec's tool rule. Fixed: they follow the run's ownership rules, and D13 and D14 record the gate decisions.

The rows are renumbered from R52: draft R59 is now R52, draft R62 R53, the Monitor prompt R54 and the withdrawn tools R55. `migration\f08.md` cites only R1 to R45, which did not change.

### Review round of 2026-12-18

The review of this check found two gaps and two smaller faults. Each was checked in the reference before it was fixed.

13. **SendUserMessage's input keys were missing.** Its input schema in `chunk-706v46py.js` (`Hi`, which the `inputSchema` getter returns when `qR()` in `chunk-dtmdgz2w.js` holds; the other schema, `Vi`, holds only `message`) has `message`, `attachments` and `status`. Fixed: three rows under R52.
14. **SendUserFile's quotes came from other schemas.** Its input schema is `F` in `chunk-epp9py4g.js` and has four keys: `files`, `caption`, `status` and `display`. The review's suggestion to keep only `files` and `display` does not hold, because `caption` and `status` are keys of `F`, not only of the output schema `J`. Fixed: the four rows stay, and the `files`, `caption` and `display` quotes now come from `F`.
15. **Two variables of the D10 filter were in no family's list.** `CLAUDE_CODE_COWORK_SHELL_CHECK` lets the permission-mode decision in `chunk-apeq4vjx.js` answer "ask" for auto mode; `CLAUDE_CODE_DIFF_COPY_ROOT` names the folder of the `ccdiff-` copy that a diff is computed in (`chunk-hwq81jh1.js`). Both env-var searches were run again and every name the filter matches was read (82 names this list did not hold). Two more F08 names came out of that reading: `CLAUDE_CODE_BRIEF`, which turns brief mode on like `--brief` and so offers SendUserMessage (`chunk-8wnzpmd9.js`), and `DISABLE_BRIEF_MODE_STOP_HOOK`, which switches off brief mode's check that SendUserMessage delivered the reply before the Turn ends (`chunk-7pst6nva.js`). Fixed: four rows (R32, R44, R52, R52); R44 and R52 name their variables; the completeness statement names where each of the other 78 names went.
16. **Input-key quotes from output schemas or calls.** Besides the five the review named, the quotes of `AskUserQuestion.questions`, `.answers`, `.annotations`, `.questions.options.description`, `.questions.options.preview`, `Edit.file_path`, `Edit.new_string`, `LSP.filePath`, the five NotebookEdit keys, `REPL.code` and `Write.content` showed an output schema or a call. Fixed: each quote is now a fragment of the tool's input schema. TodoWrite's item keys are in `shs` of `chunk-apeq4vjx.js`, which `chunk-706v46py.js` imports as `Con`; Read's `allow_large` is written `[fUe]`, and `chunk-0a6z623j.js` defines `fUe="allow_large"`.
17. **AskUserQuestion's extended schema was not listed key by key.** When `CLAUDE_CODE_QUESTION_EXTENDED` (an F08 row) turns extended questions on, the input schema is `xe`, with a `title` key and questions that take `kind`, `description`, `placeholder`, `min`, `max`, `step`, `defaultValue` and `unit`. Fixed: nine rows under R20.
18. **`dangerouslyDisableSandbox` sat under R1 and R10.** R46 owns the key's meaning, and R1 does not name it. Fixed: both rows go to R46.

The surface list now holds 111 input keys of 22 tools and 88 variables.

## Boundary items

Items this family leaves to another family, or shares with one, for the orchestrator's comparison of the fifteen surface lists:

| Item | Should own it | Note |
|---|---|---|
| ScheduleWakeup, CronCreate, CronDelete, CronList, Monitor, Yield, Poll, EnterWorktree, ExitWorktree, with their input keys, and `CLAUDE_CODE_DISABLE_CRON` | F12 | background tasks, scheduling and worktrees; the F12 draft does not list them yet |
| ListAgents, SendMessage, SendFile, SubagentHandback, Workflow, with their input keys | F12 | teams and workflows; not listed by the F12 draft yet |
| ListMcpResourcesTool, ReadMcpResourceTool, ReadMcpResourceDirTool, RefreshMcpTools, WaitForMcpServers, ReadWidgetContext, with their input keys, and `CLAUDE_CODE_ENABLE_REFRESH_MCP_TOOLS` | F11 | MCP clients; not listed by the F11 draft yet |
| memory_list, memory_read, memory_write; ClaudeDesign, DesignSync, Projects, SendToProject, SendToProjectContext, Artifact, ArtifactComments, ArtifactData, ArtifactCheck, AppifactRepl and the `CLAUDE_CODE_ARTIFACT_*` variables; ReadCloudSession, RemoteTrigger, ReadNotifications, FetchInboxMessage; the nine `self_hosted_runner_*` tools; ListConnectors, SearchMcpRegistry, SuggestConnectors, SuggestPluginInstall, SuggestSkills, PublishPlugin; ShareOnboardingGuide, ShowOnboardingRolePicker, OfferChromeSetup, SendFeedback | F14 | the vendor's hosted services; not listed by the F14 draft yet |
| PushNotification and its keys `message`, `status`; propose_skills and its key `proposals` | F14 | enabled only in a remotely owned Session or a vendor-hosted environment |
| `CLAUDE_CODE_GOAL_CHECKIN_MINUTES` | F05 | read by `/goal`; the F05 draft lists it |
| `CLAUDE_CODE_ENABLE_TASKS` | F12 | switches the task tools; R21 names it as TodoWrite's gate without listing it |
| `CLAUDE_CODE_ATTACHMENTS_BY_PATH` | F07 or F14 | changes how attachments are sent and turns SendUserFile on; R52 names it without listing it |
| `CLAUDE_CODE_BRIEF_UPLOAD` | F07 or F14, with `CLAUDE_CODE_ATTACHMENTS_BY_PATH` | chooses how attachments are uploaded |
| `CLAUDE_CODE_REPORT_FINDINGS`, `CLAUDE_CODE_DISABLE_BG_SHELL_PRESSURE_REAP` | F12 | how a review sub-agent is launched; background shells |
| `CLAUDE_CODE_TOOL_PICTURE_SERVERS`, `CLAUDE_CODE_SDK_MCP_TOOL_IDLE_TIMEOUT`, `CLAUDE_CODE_TERMINAL_MCP_TOOLS`, `CLAUDE_CODE_EVAL_MOCKED_TOOLS` | F11 | tools of tool servers; no family lists them yet |
| `OTEL_LOG_TOOL_CONTENT`, `OTEL_LOG_TOOL_DETAILS` | F04 | with the other `OTEL_*` names; not listed yet |
| `CCR_CHECKPOINT_URL`, `SANDBOX_OFFICE_PDF_DIR`, `SANDBOX_OFFICE_PDF_SEND`, `CLAUDE_RUNNER_HOST_DISABLES_AUTO_MODE` | F14 | remote Sessions and runner hosts; the last one disables auto mode (R32) only when a runner host sets it |
| `CLAUDE_CODE_COWORK_GUEST_WRITES_CONFIG`, `CONTAINER_SANDBOX_MOUNT_POINT` | F13, F15 | host and container detection; not listed yet |
| `CLAUDE_CODE_QUESTION_PREVIEW_FORMAT` | F08 | the F02 draft also lists it; it sets the AskUserQuestion tool's preview format (R20) |
| `fileCheckpointingEnabled`, `CLAUDE_CODE_DISABLE_FILE_CHECKPOINTING`, `CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING` | F08 | the F06 draft also lists them; F08's column names checkpoints, F06's names rewind (R45) |
| `permission:toggleDebug` and every other keybinding action | F02 | the F02 draft lists them; F08 lists none (D4) |

## Root spec

The root spec's ownership rule still reads "A tool belongs to F08, except the Agent tool and the task tools (F12), the Skill tool (F10) and the tools a tool server contributes (F11)" (product-parity, "Ownership in practice"). The run's ownership rules of 2026-12-18, which this check applied, give the background, scheduling, worktree, team and workflow tools to F12, the MCP resource tools to F11 and the hosted tools to F14. This family does not edit the root spec; the conflict is reported to the orchestrator for the amendment after ticket 21.
