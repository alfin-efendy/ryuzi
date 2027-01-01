# Surface: F06 Sessions and history

Every item that the extraction method of the root spec ([product-parity](../../2026-12-17-product-parity/spec.md), "The reference extraction method") returns for F06, with its owning requirement of [spec.md](../spec.md). The ownership rules of this family are in spec.md, "Ownership in this family".

| Item | Kind | Reference evidence | Requirement |
|---|---|---|---|
| `--continue / -c` | option | chunk-ht86dyvc.js: ".option("-c, --continue","Continue the most recent conversation" | R2 |
| `--fork-session` | option | chunk-ht86dyvc.js: ".option("--fork-session","When resuming, create a new session ID" | R5 |
| `--from-pr` | option | chunk-ht86dyvc.js: ".option("--from-pr [value]","Resume a session linked to a PR" | R35 |
| `--name / -n` | option | chunk-ht86dyvc.js: ".option("-n, --name <name>","Set a display name for this session" | R17 |
| `--no-session-persistence` | option | chunk-ht86dyvc.js: ".option("--no-session-persistence","Don't save sessions to disk" | R7 |
| `--reply-on-resume` | option | chunk-ht86dyvc.js: "new wi("--reply-on-resume","When resuming, immediately query" | R32 |
| `--resume / -r` | option | chunk-ht86dyvc.js: ".option("-r, --resume [value]","Resume a conversation by session ID or name" | R3 |
| `--resume-drops-turn` | option | chunk-ht86dyvc.js: "new wi("--resume-drops-turn <message id>","With --resume-session-at in print mode" | R25 |
| `--resume-session-at` | option | chunk-ht86dyvc.js: "new wi("--resume-session-at <message id>","When resuming, only messages up to" | R25 |
| `--rewind-files` | option | chunk-ht86dyvc.js: "new wi("--rewind-files <user-message-id>","Restore files to how they were" | R24 |
| `--session-began-as-copy` | option | chunk-ht86dyvc.js: "new wi("--session-began-as-copy <value>","Sent by the server" | R33 |
| `--session-id` | option | chunk-ht86dyvc.js: ".option("--session-id <uuid>","Use a specific session ID" | R6 |
| `--session-mirror` | option | chunk-ht86dyvc.js: "new wi("--session-mirror","Emit transcript_mirror frames on stdout" | R36 |
| `import-conversations --cwd` | option | chunk-sk23fbq3.js: ".option("--cwd <dir>","Archive directory the imported sessions anchor to"" | R37 |
| `import-conversations --dry-run` | option | chunk-sk23fbq3.js: ".option("--dry-run","Parse and verify manifest without writing files"" | R37 |
| `import-conversations` | subcommand | chunk-sk23fbq3.js: "command("import-conversations <exportPath>",{hidden:!0})" | R37 |
| `/branch` | slash-command | chunk-apeq4vjx.js: "name:"branch",description:"Create a branch of the current conversation" | R20 |
| `/clear` | slash-command | chunk-apeq4vjx.js: "name:"clear",description:"Start a new session with empty context" | R18 |
| `/export` | slash-command | chunk-apeq4vjx.js: "name:"export",description:"Export this session to a file or clipboard"" | R19 |
| `/fork` | slash-command | chunk-apeq4vjx.js: "name:"fork",description:"Copy this conversation into a new background session" | R21 |
| `/insights` | slash-command | chunk-apeq4vjx.js: "name:"insights",description:"Generate a report analyzing your Claude Code sessions"" | R38 |
| `/recap` | slash-command | chunk-nwkv1jsp.js: "name:"recap",description:"Generate a one-line session recap now"" | R30 |
| `/rename` | slash-command | chunk-apeq4vjx.js: "name:"rename",aliases:["name"],description:"Rename the current conversation"" | R17 |
| `/resume` | slash-command | chunk-apeq4vjx.js: "name:"resume",get description(){return"Resume a previous session"}" | R4 |
| `/rewind` | slash-command | chunk-apeq4vjx.js: "name:"rewind",aliases:["checkpoint","undo"]" | R22 |
| `awaySummaryEnabled` | setting-key | chunk-w5hzhzjk.js: "awaySummaryEnabled:()=>M().optional()" | R30 |
| `cleanupPeriodDays` | setting-key | chunk-w5hzhzjk.js: "cleanupPeriodDays:()=>T().int().positive().optional()" | R26 |
| `desktopSessionCleanupPeriodDays` | setting-key | chunk-w5hzhzjk.js: "desktopSessionCleanupPeriodDays:()=>T().int().nonnegative().optional()" | R27 |
| `CLAUDE_CODE_CHILD_SESSION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CHILD_SESSION:()=>KC" | R29 |
| `CLAUDE_CODE_DISABLE_RESUME_LOAD_GOODBYE_SKIP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_RESUME_LOAD_GOODBYE_SKIP:()=>os" | R33 |
| `CLAUDE_CODE_DISABLE_TRANSCRIPT_READ_AHEAD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_TRANSCRIPT_READ_AHEAD:()=>Ns" | R33 |
| `CLAUDE_CODE_ENABLE_AWAY_SUMMARY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_AWAY_SUMMARY:()=>bs" | R30 |
| `CLAUDE_CODE_ENABLE_REMOTE_RECAP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_REMOTE_RECAP:()=>zs" | R33 |
| `CLAUDE_CODE_FORCE_SESSION_PERSISTENCE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FORCE_SESSION_PERSISTENCE:()=>oD" | R29 |
| `CLAUDE_CODE_PROJECT_DIR_NAME` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PROJECT_DIR_NAME:()=>CU" | R42 |
| `CLAUDE_CODE_PROJECTS_SESSION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PROJECTS_SESSION:()=>sO" | R42 |
| `CLAUDE_CODE_RELAUNCH_RESUME_HINT_FLAGS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RELAUNCH_RESUME_HINT_FLAGS:()=>iU" | R15 |
| `CLAUDE_CODE_RESUME_CACHE_WARM` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RESUME_CACHE_WARM:()=>Nx" | R34 |
| `CLAUDE_CODE_RESUME_FILES_KEPT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RESUME_FILES_KEPT:()=>zx" | R32 |
| `CLAUDE_CODE_RESUME_FROM_SESSION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RESUME_FROM_SESSION:()=>FU" | R33 |
| `CLAUDE_CODE_RESUME_HINT_COMMAND` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RESUME_HINT_COMMAND:()=>dU" | R15 |
| `CLAUDE_CODE_RESUME_INTERRUPTED_TURN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RESUME_INTERRUPTED_TURN:()=>lx" | R32 |
| `CLAUDE_CODE_RESUME_INTERRUPTED_TURN_MAX_AGE_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RESUME_INTERRUPTED_TURN_MAX_AGE_MS:()=>Bx" | R32 |
| `CLAUDE_CODE_RESUME_PROMPT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RESUME_PROMPT:()=>fU" | R32 |
| `CLAUDE_CODE_RESUME_REASON` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RESUME_REASON:()=>mx" | R32 |
| `CLAUDE_CODE_RESUME_SESSIONSTART_HOOKS_WAIT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RESUME_SESSIONSTART_HOOKS_WAIT_MS:()=>ux" | R33 |
| `CLAUDE_CODE_RESUME_SHOWS_CUT_OFF_CALLS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RESUME_SHOWS_CUT_OFF_CALLS:()=>Qx" | R32 |
| `CLAUDE_CODE_RESUME_SOURCE_ALIVE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RESUME_SOURCE_ALIVE:()=>Px" | R32 |
| `CLAUDE_CODE_RESUME_THRESHOLD_MINUTES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RESUME_THRESHOLD_MINUTES:()=>XN" | R31 |
| `CLAUDE_CODE_RESUME_TOKEN_THRESHOLD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RESUME_TOKEN_THRESHOLD:()=>kN" | R31 |
| `CLAUDE_CODE_RESUME_TOLERATES_CONTEXT_APPENDS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RESUME_TOLERATES_CONTEXT_APPENDS:()=>Jx" | R32 |
| `CLAUDE_CODE_RESUME_TOLERATES_CONTEXT_SEEDS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RESUME_TOLERATES_CONTEXT_SEEDS:()=>$x" | R32 |
| `CLAUDE_CODE_SESSION_ATTENDED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SESSION_ATTENDED:()=>yC" | R42 |
| `CLAUDE_CODE_SESSION_BEGAN_AS_COPY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SESSION_BEGAN_AS_COPY:()=>YU" | R33 |
| `CLAUDE_CODE_SKIP_PROJECT_BACKFILL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKIP_PROJECT_BACKFILL:()=>dD" | R42 |
| `CLAUDE_CODE_SKIP_PROMPT_HISTORY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKIP_PROMPT_HISTORY:()=>fD" | R28 |
| `CLAUDE_CODE_STARTER_SAVES_NOTHING` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_STARTER_SAVES_NOTHING:()=>YC" | R42 |
| `CLAUDE_CODE_TRANSCRIPT_LOCAL_GC` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TRANSCRIPT_LOCAL_GC:()=>hD" | R26 |
| `CLAUDE_CODE_TRANSCRIPT_SLIM_TOOL_RESULTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TRANSCRIPT_SLIM_TOOL_RESULTS:()=>Mx" | R33 |
| `CLAUDE_CODE_TRANSCRIPT_TAIL_LOAD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TRANSCRIPT_TAIL_LOAD:()=>ax" | R33 |
| `CLAUDE_IMPORT_CONVERSATIONS` | env-var | chunk-gw03y702.js: "CLAUDE_IMPORT_CONVERSATIONS:()=>xO" | R37 |
| `CLAUDE_SNIP` | env-var | chunk-gw03y702.js: "CLAUDE_SNIP:()=>zI" | R42 |
| `ENABLE_SESSION_PERSISTENCE` | env-var | chunk-gw03y702.js: "ENABLE_SESSION_PERSISTENCE:()=>cA" | R41 |
| `.last-cleanup` | other | chunk-a14k6j9k.js: "await Ge(pe(rt(),".last-cleanup"))" | R26 |
| `[Tool call interrupted: the session ended before this call's result was recorded` | other | chunk-w02vvyx8.js: "rE="[Tool call interrupted: the session ended before this call's result was recorded" | R8 |
| `Can't save conversation to` | other | strings 2.1.358: "Can't save conversation to " | R43 |
| `Can't save this conversation` | other | strings 2.1.358: "Can't save this conversation " | R43 |
| `Conversation exported to` | other | chunk-6wm56x2x.js: "Conversation exported to ${u}" | R19 |
| `Couldn't export conversation` | other | chunk-6wm56x2x.js: "Couldn't export conversation: ${S instanceof Error?S.message" | R19 |
| `Error: --no-session-persistence only works with --print.` | other | chunk-8wnzpmd9.js: "Zn("Error: --no-session-persistence only works with --print.")" | R7 |
| `Error: --resume requires a valid session ID or session title when used with --print` | other | chunk-jweyq8hm.js: "Error: --resume requires a valid session ID or session title when used with --print" | R3 |
| `Error: --session-id with --continue or --resume also needs --fork-session.` | other | chunk-8wnzpmd9.js: "error:"Error: --session-id with --continue or --resume also needs --fork-session."" | R6 |
| `Error: Invalid session ID. Must be a valid UUID.` | other | chunk-8wnzpmd9.js: "Zn("Error: Invalid session ID. Must be a valid UUID.")" | R6 |
| `Error: Session ID <id> is already in use.` | other | chunk-8wnzpmd9.js: "Error: Session ID ${s} is already in use." | R6 |
| `Found <n> sessions matching <value>` | other | chunk-nba0gj6y.js: "Found ${u.count} sessions matching" | R4 |
| `history.jsonl` | other | chunk-9vzwnp08.js: "let re=S(a,"history.jsonl")" | R28 |
| `import-conversations is not enabled` | other | chunk-kvxekb8a.js: "Zn("import-conversations is not enabled")" | R37 |
| `new messages can't be resumed` | other | chunk-7efwbsvy.js: "new messages can't be resumed" | R43 |
| `No conversation found to continue` | other | chunk-sk23fbq3.js: ""No conversation found to continue"" | R2 |
| `No conversation found with session ID:` | other | chunk-sk23fbq3.js: "No conversation found with session ID: ${U}" | R3 |
| `No sessions in this project yet` | other | chunk-a0n7jvjg.js: ""No sessions yet":"No sessions in this project yet"" | R4 |
| `projects` | other | chunk-37jzrm2a.js: "function Op(){return S(rt(),"projects")}" | R1 |
| `restart with CLAUDE_CODE_FORCE_SESSION_PERSISTENCE=1 to keep future transcripts` | other | chunk-7efwbsvy.js: "restart with CLAUDE_CODE_FORCE_SESSION_PERSISTENCE=1 to keep future transcripts" | R29 |
| `Resume cancelled` | other | chunk-nba0gj6y.js: "r("Resume cancelled",{display:"system"})" | R4 |
| `Resume this session with:` | other | chunk-apeq4vjx.js: ""Resume this session with:",_,""]" | R15 |
| `Session <value> was not found.` | other | chunk-nba0gj6y.js: "case"sessionNotFound":return`Session ${He.bold(u.arg)} was not found.`" | R4 |
| `Session renamed to:` | other | chunk-cve7j00x.js: "Session renamed to: ${n}" | R17 |
| `Skipped a session that another Claude Code session started.` | other | chunk-apeq4vjx.js: "Skipped a session that another Claude Code session started." | R2 |
| `This conversation is also open in` | other | strings 2.1.358: "This conversation is also open in " | R10 |
| `Transcript writes are failing` | other | chunk-7efwbsvy.js: "Transcript writes are failing (" | R43 |
| `Your most recent conversation is running in the background` | other | chunk-mq4kdwa6.js: "Your most recent conversation is running in the background (session ${e.sessionId})" | R2 |

## Completeness

Searched, on 2026-12-18, with the commands of the root spec from the reference's `modules` folder. Every count equals the root spec's count of 2026-12-18:

- `option`: 124 `.option(` registrations and 121 `new wi(`/`new ekt(` options. F06 takes the 13 root options whose effect is a Session's persistence, reopening, forking, naming or rewinding (spec, "Ownership in this family"), and the 2 options of the hidden subcommand `import-conversations`, read in `chunk-sk23fbq3.js`.
- `subcommand`: 77. F06 takes `import-conversations`. `purge [path]` is F15's, and `export` belongs to the code-review eval commands of `chunk-bpn1k3jq.js`, not to Sessions.
- `slash-command`: 101 names, plus `rewind`, read in `chunk-apeq4vjx.js` because its `name` follows other fields. F06 takes 9 (`/branch`, `/clear`, `/export`, `/fork`, `/insights`, `/recap`, `/rename`, `/resume`, `/rewind`). `/copy` is left to F13, `/session` to F14, and `/background`, `/stop` and `/tasks` to F12 (spec D5, D6).
- `keybinding-action`: 178. None is F06's: the `history:*`, `historySearch:*`, `messageSelector:*` and `transcript:*` actions are F02's keybindings.
- `setting-key`: 237. F06 takes 4 (`awaySummaryEnabled`, `cleanupPeriodDays`, `desktopSessionCleanupPeriodDays`, `terminalTitleFromRename`), found among the members whose description names a session, a transcript, history, cleanup, a checkpoint, a rename or a recap. `fileCheckpointingEnabled` is F08's (checkpoints, spec D4), `autoUploadSessions` is F14's (hosted sharing), `idleCompaction` F07's, and `fastModePerSessionOptIn` F04's.
- `env-var`: 1427 registry names and 390 `process.env` names, 1547 distinct. The names holding `SESSION`, `RESUME`, `HISTORY`, `TRANSCRIPT`, `CHECKPOINT`, `FORK`, `TITLE`, `AWAY`, `IMPORT` or `PERSIST` were read one by one in the chunks that use them (spec D12). F06 takes 29.
- `hook-event`: 35 names. None is F06's: `SessionStart` and `SessionEnd` are F10's hook events.
- `tool`: 52 files and 93 definitions. None is F06's, so `tool-input-key` was not read for F06.
- `message-subtype`: 87 items. None is F06's: F01 owns every message subtype (f01 D1).
- `control-subtype`: 111 and 177. None is F06's: they belong to F11, including `rewind_files` and the session control subtypes.
- `other`: the Session refusal and notice strings, the synthetic interrupted-call text, the export messages, the profile's `projects` folder, `history.jsonl` and `.last-cleanup`, read in the chunks named in their rows.

Not reached:

- Names of the env-var filter left to other families after reading: `CLAUDE_CODE_SESSION_ID`, `CLAUDE_CODE_SESSION_NAME`, `CLAUDE_CODE_SESSION_KIND`, `CLAUDE_CODE_SESSION_LOG`, `ENABLE_SESSION_BACKGROUNDING`, `CLAUDE_BG_SESSION_CREDENTIAL`, `CLAUDE_BG_SESSION_PERMISSION_RULES` and `CLAUDE_CODE_DISABLE_NESTED_SESSION_ID` (background Sessions and the child processes of a Session, F12); `CLAUDE_CODE_EMIT_SESSION_STATE_EVENTS` and `CLAUDE_CODE_SDK_READS_SESSION_STATE` (the programmatic client, F11); `CLAUDE_CODE_FIRST_CALL_THINKING_TITLES` (thinking, F05); `CLAUDE_CODE_SYNC_SESSION_REFS` (skills, F10); `CLAUDE_CODE_DISABLE_TERMINAL_TITLE` (the terminal title, F02); `CLAUDE_CODE_SESSIONEND_HOOKS_TIMEOUT_MS` (hooks, F10); `CLAUDE_CODE_FORK_SUBAGENT` and `CLAUDE_CODE_SUBAGENT_HISTORY` (sub-agents, F12); the names of the remote, bridge, cloud, ingress, runner, OTel and terminal multiplexer sessions (F14, F15, F13); and `CLAUDE_CODE_SESSION_ORIGIN` and `CLAUDE_CODE_SESSION_CREATED_AT_MS`, which only label telemetry and were not placed.
- `CLAUDE_CODE_DISABLE_FILE_CHECKPOINTING` and `CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING` were read and left to F08, whose scope names checkpoints (spec D4).
- Env-var names without one of the filter's words whose effect may still be F06's were not read.
- The record keys of a journal were not listed one by one; the fixtures under `tests/fixtures/sessions/` record them.
- The second `/fork` descriptor, "Start a background agent with the full conversation", enabled when its condition holds, was not traced; it shares the item `/fork` (R21).
- `--parent-session-id` (analytics correlation, registered on a teammate command) was left to F12.
- `--session-tunnel` (an HTTP transport option that dials the session tunnel for tool calls, F11) and `--remote-control-session-name-prefix` (Remote Control Session names, F14) hold `session` and were left to their families.
- The final review of 2026-12-18 compared every name the searches print, and every boundary item, with the fifteen surface lists (product-parity D47). It added 6 rows here (6 `env-var`) under R42. The reading of the changes up to 2.1.358 and the second reading of 2.1.337 on 2027-01-01 added 9 `other` rows under R2, R4, R10 and R43. Names that are no product item are listed in [not-product-items.md](../../2026-12-17-product-parity/research/not-product-items.md) of the root spec.
