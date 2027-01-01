---
title: "F06 Sessions and history: the journal, resume, continue, fork, rewind, export, Session names, retention and prompt history"
spec_id: f06-sessions-and-history
status: in-progress
size: standard
created: 2026-12-18
approved: "2027-01-01 by alfin-efendy"
approved_digest: "sha256:7c83b776f419639d609bf696b912ee82648b18a75bb61d4077fc1744ae64abf2"
language: id
published: []
tickets: ""
tracker: ""
tracker_epic: ""
---

# F06 Sessions and history: the journal, resume, continue, fork, rewind, export, Session names, retention and prompt history

## Summary

This family spec lists every capability of Claude Code 2.1.337 (the reference) that the root spec `product-parity` places in F06: Session persistence and the journal, recovery after a crash, resume, continue, fork, rewind and export, Session names and titles, transcript retention and the prompt history. Each capability is one requirement row with its reference evidence and its scope. The state of each row and its proof live in [ledger.md](ledger.md), and every reference item of the family is listed with its owning row in [research/surface.md](research/surface.md). Agents are the main readers.

## Intent and success

The family's story, from the root spec: "As a returning user, I can find, resume, fork or export the right Session, or opt out of persistence." Its distinguishing observation: "Restart after an interrupted append; show the valid prefix and recovery state, not a fabricated success. A fork keeps ancestry without changing its parent. Restoring history need not restore files."

The owner's words on the rewrite (2026-12-17): "tetap fokus kita rewrite claude code 1:1 dengan perbedaan hanya di provider yang agnostic".

- **SC1** An agent picks any row of `research/surface.md`, finds its requirement in this file, and, for a requirement whose scope is `in`, finds its state, proof or gap in `ledger.md`.
- **SC2** `spec.mjs check` passes on this file, and `make docs-check` reports no failure for this folder other than the open ticket cells of `ledger.md` (until the family's tickets exist) and the old ids and paths of the verbatim register part.

## Goals, non-goals, anti-goals

- Goal: every F06 item the extraction method of the root spec returns is owned by one row here.
- Goal: a returning user can tell from the ledger which reopen, recovery, fork, rewind and export behaviours Ryuzi matches today.
- Non-goal: closing a gap or measuring the reference again. Rows without a measurement stay `unmeasured`.
- Non-goal: the shape of the records a Session writes on stdout (F01) and the keys that drive the resume picker or the rewind selector (F02).
- Anti-goal: a recovery that reports success over a damaged journal, or a reopen that runs an Action again.

## Requirements

| Id | Capability | Reference evidence | Scope |
|---|---|---|---|
| **R1** | A Session with persistence writes one append-only journal named by its Session ID under the profile's project folder, whose key is the working directory with every character outside `A-Z`, `a-z` and `0-9` replaced by `-` (cut with a hash past 200 characters); the same ID is the result's `session_id` and the request's Session header. | chunk-37jzrm2a.js: "function Op(){return S(rt(),"projects")}"; chunk-s76dz0sg.js: "function _Oo(r){return r.replace(/[^a-zA-Z0-9]/g,"-")}"; research/register.md, "Print create" | in; Deviates: ADR 0010, ADR 0054 |
| **R2** | `-c`/`--continue` reopens the newest Session of the working directory with its whole history; in print mode with none it starts a new Session silently, and in the shell it prints `No conversation found to continue` and exits 1; a newest Session that runs in the background is named and not opened. | chunk-ht86dyvc.js: ".option("-c, --continue","Continue the most recent conversation"; chunk-mq4kdwa6.js: "Your most recent conversation is running in the background (session ${e.sessionId})"; research/register.md, "Print continue" | in |
| **R3** | `-r`/`--resume <value>` reopens the Session the value names, by ID or by title, from any workspace, and refuses an unknown ID or, in print mode, a value that is neither with the recorded message, exit 1, no request and no file change; in the shell a value that names no one Session opens the picker with the value as its search text. | chunk-ht86dyvc.js: ".option("-r, --resume [value]","Resume a conversation by session ID or name"; chunk-sk23fbq3.js: "if(x.length===1)no=x[0],Je=C_(no)??null;else mo=U"; research/register.md, "Print resume" and "Resume by title" | in |
| **R4** | `--resume` without a value and `/resume` open the Session picker: the project's interactive Sessions newest first with age, branch and size, search, preview, project and branch filters, rename, Enter to reopen and Esc to cancel (`Resume cancelled`); `/resume <value>` reopens the one Session it names, or says that it found none or several. | chunk-apeq4vjx.js: "name:"resume",get description(){return"Resume a previous session"}"; chunk-nba0gj6y.js: "Found ${u.count} sessions matching"; research/register.md, "Resume picker and '--continue'" | in |
| **R5** | `--fork-session` with `--resume` or `--continue` writes a new Session that copies the parent's records with their ancestry and leaves the parent file unchanged, in print mode and in the shell. | chunk-ht86dyvc.js: ".option("--fork-session","When resuming, create a new session ID"; research/register.md, "Print fork" | in |
| **R6** | `--session-id <uuid>` names a new Session, and an ID in use, an invalid ID, or the option with `--continue` or `--resume` without `--fork-session` is refused with the recorded messages before any request. | chunk-ht86dyvc.js: ".option("--session-id <uuid>","Use a specific session ID"; research/register.md, "Chosen session ID" | in |
| **R7** | `--no-session-persistence` in print mode reports a Session ID and writes no journal, reads a continued Session without changing it, and is refused outside print mode. | chunk-ht86dyvc.js: ".option("--no-session-persistence","Don't save sessions to disk"; research/register.md, "Without persistence" | in |
| **R8** | A Session whose process ended during an Action reopens with that Action's outcome reported as unknown, never runs it again, and adds no cost for the killed Turn, in print mode and in the shell. | chunk-w02vvyx8.js: "rE="[Tool call interrupted: the session ended before this call's result was recorded"; research/register.md, "Killed Action, print" | in; Deviates: ADR 0010 |
| **R9** | A journal whose last record is torn, with or without a garbage tail, reopens with its valid prefix and the recovery the reference shows, not a fabricated success. | chunk-nts0thhf.js: "var RO="No response requested.""; research/register.md, "Torn last record" | in |
| **R10** | Two processes that open one Session at once: the reference appends both without a lock, as sibling branches, says on a resume that the conversation is also open elsewhere, and the next `--continue` follows the branch of the last `last-prompt` record; Ryuzi lets one writer at a time append, refuses a second `--resume` or `--continue` of a Session another live process owns, and takes over a Session whose writer died. | chunk-apeq4vjx.js: "push({type:"last-prompt",...this.currentSessionLastPrompt"; changelog 2.1.354: "Added a notice when you resume a conversation in a terminal while it's still open"; research/register.md, "Concurrent writers" | in; Deviates: ADR 0010 |
| **R11** | A reopened, continued or forked Session's JSON result reports in `modelUsage` the Session's running token counts per Model. | chunk-ct0ywn12.js: "Cumulative like modelUsage: read the latest result rather than summing across results"; research/register.md, "Reopened 'modelUsage'" | in |
| **R12** | A Turn interrupted with Esc (during a stream or an Action) and an Action refused at its prompt are recorded so that a later reopen sends the history the reference sends. | chunk-7pst6nva.js: "!A.wasInterrupted?"no_interrupted_turn""; research/register.md, "Esc and reopen" and "Refused call, reopened" | in |
| **R13** | `-c -p` and `--resume <id> -p` reopen a Session made in the shell as the reference does. | chunk-sk23fbq3.js: "await xl("tengu_continue",{success:!1})"; research/register.md, "Print reopen of a shell Session" | in |
| **R14** | A prompt refused before transport (no key) is kept in the Session: the next answered request sends the refused prompts before the new one, and a shell launch whose only prompt was refused keeps a transcript and prints the resume hint. | chunk-apeq4vjx.js: "var GXs="Not logged in"; research/register.md, "Empty-key print refusal then continue" | in |
| **R15** | Exiting a shell that kept a transcript prints `Resume this session with:` and the resume command, repeating the launch options the reference repeats, after Turns and after the command-only launches it keeps. | chunk-apeq4vjx.js: ""Resume this session with:",_,""]"; research/register.md, "Resume hint options and retained flags" | in |
| **R16** | After a submitted prompt the Session gets an AI title from a helper request; a valid JSON title reply is stored and shown, and the picker shows AI and explicit titles. | chunk-apeq4vjx.js: "{type:"ai-title",aiTitle:o,sessionId:e}"; research/register.md, "Valid JSON title" | in; Deviates: ADR 0007 |
| **R17** | `-n`/`--name <name>` and `/rename` (alias `/name`) name the Session in the prompt box, the picker and the terminal title (which `terminalTitleFromRename` of f02/R32 can turn off), and `/rename` reports `Session renamed to: <name>`. | chunk-ht86dyvc.js: ".option("-n, --name <name>","Set a display name for this session"; chunk-cve7j00x.js: "Session renamed to: ${n}" | in |
| **R18** | `/clear` (aliases `/reset`, `/new`, with an optional name) starts a new Session with empty context and keeps the old one for `/resume`. | chunk-apeq4vjx.js: "name:"clear",description:"Start a new session with empty context"; research/register.md, "'/clear' and '/export'" | in; Deviates: ADR 0027 |
| **R19** | `/export [filename]` writes the transcript as plain text to a file or the clipboard, through its dialog when no name is given, with the recorded paths, wrapping and refusals, and with known credentials masked. | chunk-apeq4vjx.js: "name:"export",description:"Export this session to a file or clipboard""; research/register.md, "'/export' dialog and paths" | in; Deviates: ADR 0027 |
| **R20** | `/branch [name]` creates a branch of the current conversation at this point. | chunk-apeq4vjx.js: "name:"branch",description:"Create a branch of the current conversation" | in |
| **R21** | `/fork` copies the conversation into a new background Session and keeps working in the current one. | chunk-apeq4vjx.js: "name:"fork",description:"Copy this conversation into a new background session" | in |
| **R22** | `/rewind` (aliases `/checkpoint`, `/undo`) and its message selector restore the conversation, the files, or both, to an earlier prompt, or summarize from or up to it, after a confirmation, and the restored branch survives a reopen. Text that is typed while the menu is open closes it and goes into the prompt. The Session takes the prompt's permission mode, except that a prompt from before a resume or a branch keeps the current one unless it was sent in plan mode; the agents and the background commands that the removed messages started are stopped; and a file without a usable backup is named. | chunk-apeq4vjx.js: "name:"rewind",aliases:["checkpoint","undo"]"; changelog 2.1.354: "Changed `/rewind` to keep the current permission mode when you pick a prompt from"; changelog 2.1.347: "Fixed `/rewind` leaving agents running that the removed messages had started"; changelog 2.1.341: "background commands after you rewind"; changelog 2.1.349: "it now closes the menu and goes into the prompt"; research/register.md, "Digit choices on the rewind summarize confirmation" | in |
| **R23** | The rewind confirmation offers to restore code (alone or with the conversation) only when file snapshots exist for the chosen prompt, and the conversation alone otherwise; whether snapshots are taken (`fileCheckpointingEnabled` and the file checkpointing variables) is F08's. | chunk-7efwbsvy.js: "{value:"both",label:"Restore code and conversation"}" | in |
| **R24** | `--rewind-files <user-message-id>` with `--resume` restores the files to how they were at that user message and exits, with status 1 when missing backups left nothing restored. | chunk-ht86dyvc.js: "new wi("--rewind-files <user-message-id>","Restore files to how they were"; changelog 2.1.347: "`--rewind-files` now exits with status 1 if that left nothing restored" | in |
| **R25** | `--resume-session-at <message id>` reopens a Session truncated after that chain entry, and `--resume-drops-turn` makes the truncating print resume refuse when the discarded range is not the declared Turn. | chunk-ht86dyvc.js: "new wi("--resume-session-at <message id>","When resuming, only messages up to" | in |
| **R26** | Transcripts older than `cleanupPeriodDays` (default 30, minimum 1) are deleted by the automatic cleanup, which records its last run in `.last-cleanup` and does not run when the settings leave the period unknown; a non-interactive run can collect its own transcripts locally. | chunk-w5hzhzjk.js: "cleanupPeriodDays:()=>T().int().positive().optional()"; chunk-a14k6j9k.js: "await Ge(pe(rt(),".last-cleanup"))"; chunk-zfd91rnv.js: "Skipping cleanup: a settings file could not be read or parsed" | in |
| **R27** | `desktopSessionCleanupPeriodDays` caps the retention of transcripts that a desktop host wrote; it waits for Ryuzi's desktop app (product-parity/D17, ADR 0076). | chunk-w5hzhzjk.js: "desktopSessionCleanupPeriodDays:()=>T().int().nonnegative().optional()" | deferred: server and web-app phase |
| **R28** | Each prompt submitted in the shell is appended to the profile's `history.jsonl` with its project and Session, recalled from there in later launches, and not written when `CLAUDE_CODE_SKIP_PROMPT_HISTORY` is set. | chunk-9vzwnp08.js: "let re=S(a,"history.jsonl")"; chunk-gw03y702.js: "CLAUDE_CODE_SKIP_PROMPT_HISTORY:()=>fD" | in |
| **R29** | A Session started inside another Session (the inherited child marker) keeps no transcript and says so, unless `CLAUDE_CODE_FORCE_SESSION_PERSISTENCE` is set. | chunk-7efwbsvy.js: "restart with CLAUDE_CODE_FORCE_SESSION_PERSISTENCE=1 to keep future transcripts" | in |
| **R30** | `/recap` generates a one-line Session recap now, in the shell and in print mode, and the recap shown on return after 5 or more minutes away follows `awaySummaryEnabled` and `CLAUDE_CODE_ENABLE_AWAY_SUMMARY`. | chunk-nwkv1jsp.js: "name:"recap",description:"Generate a one-line session recap now""; chunk-w5hzhzjk.js: "awaySummaryEnabled:()=>M().optional()" | in |
| **R31** | The return notice on a reopened Session past the idle time and token thresholds (`CLAUDE_CODE_RESUME_THRESHOLD_MINUTES`, default 70, and `CLAUDE_CODE_RESUME_TOKEN_THRESHOLD`, default 100000), which the reference shows only when the vendor's flag `tengu_gleaming_fair_reuse` (default off) is on, and which no option, variable or setting can turn on. | chunk-7efwbsvy.js: "if(!S("tengu_gleaming_fair_reuse",!1))return null" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D46) |
| **R32** | A Session whose worker was restarted resumes its interrupted Turn as the resume variables direct (the prompt, the reason, the maximum age, cut-off calls, kept files), and `--reply-on-resume` queries at once when the loaded transcript ends in a user message. | chunk-gw03y702.js: "CLAUDE_CODE_RESUME_INTERRUPTED_TURN:()=>lx"; chunk-ht86dyvc.js: "new wi("--reply-on-resume","When resuming, immediately query" | in |
| **R33** | A Session hosted by a remote worker loads, copies and recaps its transcript as the server directs (`--session-began-as-copy`, read-ahead, slim tool results, tail load, the resume source and the remote recap); it waits for Ryuzi's own server (product-parity/D5, ADR 0076). | chunk-ht86dyvc.js: "new wi("--session-began-as-copy <value>","Sent by the server" | deferred: server and web-app phase |
| **R34** | Reopening a Session warms the Provider's prompt cache unless `CLAUDE_CODE_RESUME_CACHE_WARM` is false. | chunk-gw03y702.js: "CLAUDE_CODE_RESUME_CACHE_WARM:()=>Nx" | Withdrawn (2027-01-01: not-copied: not applicable, product-parity/D46) |
| **R35** | `--from-pr [value]` resumes a Session linked to a pull request by number or URL, or picks from a list; a Session is linked when one of its commands creates the pull request. | chunk-ht86dyvc.js: ".option("--from-pr [value]","Resume a session linked to a PR"; chunk-19h2agpx.js: "let[{linkSessionToPR:h},{getSessionId:g}]=await Promise.all" | in |
| **R36** | `--session-mirror` mirrors the Session's journal entries to a programmatic host's Session store as `transcript_mirror` records (f01/R44). | chunk-ht86dyvc.js: "new wi("--session-mirror","Emit transcript_mirror frames on stdout" | in |
| **R37** | `import-conversations <exportPath>`, enabled by `CLAUDE_IMPORT_CONVERSATIONS`, imports exported conversations as Sessions anchored at `--cwd`, or checks the archive with `--dry-run`; import waits until after the first release (product-parity/D15). | chunk-sk23fbq3.js: "command("import-conversations <exportPath>",{hidden:!0})" | deferred: after the first release |
| **R38** | `/insights` generates a report that analyzes the user's Sessions. | chunk-apeq4vjx.js: "name:"insights",description:"Generate a report analyzing your Claude Code sessions"" | in |
| **R39** | A Session reopened by `--resume`, `--continue`, a fork or `/resume` starts in the permission mode the reference picks after print Turns, plan dialog choices and write choices. | chunk-apeq4vjx.js: "z.push({type:"permission-mode",permissionMode:Q,sessionId:_})"; research/register.md, "Permission modes across '--resume', '--continue', forks, '/resume' and dialogs" | in |
| **R40** | The Session's task list survives a resume, is separate in a second Session, and is handled by `/clear` as the reference handles it. | chunk-apeq4vjx.js: "The TodoWrite tool hasn't been used recently." | in |
| **R41** | `ENABLE_SESSION_PERSISTENCE`, which the reference registers and never reads. | chunk-gw03y702.js: "ENABLE_SESSION_PERSISTENCE:()=>cA" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |
| **R42** | Internal switches of Session storage that change no behaviour a user or a script can observe: the project folder name and its backfill, an attended marker, a starter that saves nothing and a snip marker. | chunk-gw03y702.js: "CLAUDE_CODE_PROJECTS_SESSION:()=>sO" | Withdrawn (2026-12-18: not-copied: not applicable, product-parity/D23) |
| **R43** | When the journal of a Session cannot be written, the Turn goes on, the shell shows a warning at the first failed save that names the reason or the folder, and a print run warns that its transcript is not saved. | changelog 2.1.354: "it now shows at the first failed save and names the folder"; changelog 2.1.340: "when `claude -p` can't save its transcript"; chunk-7efwbsvy.js: "recent messages may not be saved for resume" | in |

Acceptance examples:

- R2: Given a workspace with one print Session, when `ryuzi -c -p "<prompt>"` runs, then the same Session ID is reported, its journal gains the new Turn after the previous leaf and the whole history is sent.
- R3: Given an unknown UUID, when `ryuzi --resume <uuid> -p x` runs, then stderr is `No conversation found with session ID: <uuid>`, stdout is empty, the exit status is 1 and no request is sent.
- R5: Given a print Session, when `ryuzi --resume <id> --fork-session -p x` runs, then a new Session holds the parent's records with their ancestry and the parent's file is unchanged byte for byte.
- R8: Given a print run killed during a Bash call, when the Session is reopened with `-c -p`, then the call's result is reported as an unknown outcome and the command does not run again.
- R9: Given a journal cut inside its last assistant record, when it is reopened, then the valid prefix is sent and nothing reports the cut record as complete.
- R22: Given three prompts that each edited a file, when `/rewind` restores both to the second prompt, then the file holds its content from before that prompt and the next prompt continues from the restored branch.
- R43: Given a file in the place of the project's folder under `projects`, when a prompt is sent in the shell, then its reply is shown and a warning names the folder.

Notes on rows:

- The records that a Session writes on stdout (`system/session_state_changed`, `session_title_changed`, `session_writes_lost`, `checkpoint_done`, `rewind_stand_in`, `away_summary`, `transcript_mirror` and others) are F01's (f01/R36, f01/R37, f01/R44); the rows here own the behaviour that makes them.
- The keys of the resume picker, the message selector, the transcript view and the prompt history search are F02's keybinding actions (`history:*`, `historySearch:*`, `messageSelector:*`, `transcript:*`).
- The environment message a reopen from another directory adds is F07's (the migration inventory places the old item about that environment update in F07).
- Which Model and Provider a reopened Session uses, and the consent before history goes to another Provider, are F04's.
- R21's background Session runs under F12's background Session rules; R32's restart of a worker by a background supervisor is started by F12's supervisor.
- R40's task list is the TodoWrite tool's (F08); the row owns only what survives each Session transition.
- R23 owns only the choices a rewind offers; the file snapshots before an edit and the switches that turn them off (`fileCheckpointingEnabled`, `CLAUDE_CODE_DISABLE_FILE_CHECKPOINTING`, `CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING`) are F08's, whose scope names checkpoints.

## Current state

The survey of 2026-12-17 traced 21 F06 capabilities (notes in the run's research folder of the main checkout, `ref-f04-f05-f06.md` and its detail file): 9 covered, 7 partial, 3 inventoried only, 3 missing and 1 provider-specific. In the code at this spec's base:

- Print mode creates, continues, resumes (by ID and by title), forks and names Sessions, refuses the invalid and taken IDs, keeps nothing without persistence, recovers a killed Action and a torn last record, and refuses a second writer (`apps/cli/tests/sessions.rs`).
- The shell reopens Sessions with `--continue`, `--resume` and its picker, `/resume`, forks, `/clear`, `/export` and `/rewind` (`apps/cli/tests/terminal_sessions.rs`, `apps/cli/tests/terminal_compaction.rs`). `/branch`, `/fork`, `/rename`, `/recap` and `/insights` are listed in the command menu and do nothing on Enter.
- Ryuzi appends the prompt history to `history.jsonl` (`crates/ryuzi-engine/src/adapters/output/history.rs`). It accepts `cleanupPeriodDays`, `fileCheckpointingEnabled`, `terminalTitleFromRename` and `awaySummaryEnabled` as settings keys and reads none of them. The hidden session options (`--rewind-files`, `--resume-session-at`, `--session-mirror` and others) are parsed only.
- A reopened Session reports this run's token counts in `modelUsage`, not the running counts that ADR 0049 rules.
- The verbatim register part of this family is [research/register.md](research/register.md). The old interaction contract has no section for F06.

## Constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- Ryuzi keeps its own journal and does not copy the reference's record format, except a fork's ancestry (ADR 0010, ADR 0027). The record lists of the fixtures under `tests/fixtures/sessions/` are the reference for what a Session holds and how it is chained.

## Approaches considered

1. **One row per observable Session behaviour, with the environment variables of one mechanism grouped (chosen).** The worker restart variables share R32 and the remote worker variables R33; each group can be delivered or deferred as one piece, and the surface list still names every variable.
2. One row per reference item. Rejected: about 80 rows, many of them variables that differ only in a name, and tickets that cut one mechanism many ways.
3. Leaving the host-set resume variables to F12 and F14. Rejected: their behaviour is resuming a Session, which F06 names first in family order (product-parity R6); F12 and F14 cite the rows.

## Design

### Ownership in this family

- F06's options are the root options whose effect is a Session's persistence, reopening, forking, naming or rewinding: `--continue`, `--resume`, `--fork-session`, `--session-id`, `--no-session-persistence`, `--name`, `--from-pr`, and the hidden `--rewind-files`, `--resume-session-at`, `--resume-drops-turn`, `--reply-on-resume`, `--session-began-as-copy` and `--session-mirror`.
- The hidden subcommand `import-conversations` and its options are F06's, because what it imports are Sessions; F15's import is the import of settings (product-parity/D15).
- `/fork` and `/rewind` are F06's, because fork and rewind are named in F06's scope column. The file checkpointing switches are F08's, because F08's scope column names checkpoints (the run's rule that the specific scope wins); R23 owns only the choices a rewind offers.
- `/recap` and the away summary are F06's, because the family's story is the returning user; `/insights` is F06's, because it reads the user's Sessions.
- `/copy` is left to F13 (local terminal and clipboard integration), and `/session`, `/stop`, `/background` and `/tasks` to F14 and F12.
- No keybinding action, hook event, tool, message subtype or control subtype is F06's: F02, F10, F08 and F12, F01 and F11 own those kinds.

### Files of the family

- `spec.md`: this file. It changes only when the reference or a decision changes.
- [ledger.md](ledger.md): one row per `in` requirement, with its state, proof or gap and ticket.
- [research/surface.md](research/surface.md): every F06 item, with its evidence and owning row, and the completeness statement.
- `research/verification.md`: the second agent's sample check (R10 of the docs-restructure-parity-audit spec), written before approval.

## Behaviour, edge cases and errors

- A reopen never runs an Action whose result was not recorded; its outcome is reported as unknown (R8, ADR 0010).
- A damaged tail is reported as the reference reports it; the valid prefix stays usable (R9).
- A fork, a `/clear` and a rewind never change the parent's journal (R5, R18, R22).
- A Session opened without persistence leaves no journal and does not change a continued Session's journal (R7).
- A refusal of a Session option happens before any request and before any file change (R3, R6, R7).

## Testing decisions

- The seam is AS4 of the root spec: public Session operations in a temporary workspace and profile, observed through the journal files, reopen and fork, with the mock Provider recording what each reopen sends. Print cases also observe stdout, stderr and the exit status at AS1; the picker, `/export`, `/rewind` and the exit hint are observed at AS2 on conhost (ADR 0001).
- The fixtures under `tests/fixtures/sessions/` record the reference's behaviour; a fixture that no test compares leaves its row `partial` or `measured`, with the fixture named in the gap.
- This spec itself is checked by `spec.mjs check`, `make docs-check` and the verification sample.

## Rollout

The spec is approved through `spec.mjs approve` after the second agent's check and the owner's yes. Ticket 30 of the docs-restructure-parity-audit plan then cuts the family's tickets and fills the ticket cells of the ledger. Backing out: nothing outside this folder depends on it before ticket 30.

## Decision log

| # | Decision | Options | Recommended | Decided by |
|---|---|---|---|---|
| D1 | The journal row (R1), the killed Action row (R8) and the one-writer row (R10) carry `Deviates: ADR 0010`, because Ryuzi keeps its own journal, its own unknown-outcome record and refuses a second writer where the reference lets both append | mark them; leave `in` | mark them | agent's call |
| D2 | `/clear` (R18) and `/export` (R19) carry `Deviates: ADR 0027`, because Ryuzi keeps their records out of the history it sends | mark them; leave `in` | mark them | agent's call |
| D3 | The AI title row (R16) carries `Deviates: ADR 0007`, because Ryuzi sends the title request only to the Active Model's Provider | mark it; leave `in` | mark it | agent's call |
| D4 | `/fork` and `/rewind` belong to F06, because F06's scope column names fork and rewind; the file checkpointing switches belong to F08, whose scope column names checkpoints, and R23 keeps only the rewind's choices (changed in the R10 verification) | F06 for all; F08 for the switches | F06 for the commands, F08 for the switches | agent's call |
| D5 | `/copy` belongs to F13, because its behaviour is the clipboard, not a Session's history | F13; F06 | F13 | agent's call |
| D6 | `/recap`, the away summary and `/insights` belong to F06, because no subject names them and the family's story is the returning user | F06; F02 | F06 | agent's call |
| D7 | The host-set resume variables share two rows: the worker restart (R32, `in`) and the remote worker's transcript loading (R33, `deferred: server and web-app phase` under product-parity/D5) | two rows; one row per variable; all deferred | two rows | agent's call |
| D8 | `import-conversations` is `deferred: after the first release` under product-parity/D15, which defers import | deferred; in; not-copied | deferred | agent's call |
| D9 | `desktopSessionCleanupPeriodDays` (R27) is `deferred: server and web-app phase`, because it serves a desktop host (product-parity/D17) | deferred; in | deferred | agent's call |
| D10 | `ENABLE_SESSION_PERSISTENCE` is withdrawn as not applicable under product-parity/D23, because the reference registers it and no module reads it | withdrawn; in | withdrawn | agent's call |
| D11 | The permission mode of a reopened Session (R39) and the task list across Session transitions (R40) are F06's, because the behaviour is what a reopen restores; the modes themselves are F08's | F06; F08 | F06 | agent's call |
| D12 | The env-var items of F06 are the names of the two env-var searches that hold `SESSION`, `RESUME`, `HISTORY`, `TRANSCRIPT`, `CHECKPOINT`, `FORK`, `TITLE`, `AWAY`, `IMPORT` or `PERSIST` and whose use, read in its chunk, is F06's subject; the other names of that filter are left to their families | this filter, read one by one; every name read | this filter, read one by one | agent's call |
| D13 | The return notice (R31) is withdrawn under product-parity/D46: the reference reads its thresholds only when the vendor's flag `tengu_gleaming_fair_reuse` is on, it defaults off, and no option, variable or setting turns it on locally (the reader of `CLAUDE_INTERNAL_FC_OVERRIDES`, `readEnvironmentOverrides`, is never called) | withdrawn; in | withdrawn | agent's call |
| D14 | The warm-up of the prompt cache on a reopen (R34) is withdrawn under product-parity/D46: the reference sends it only when one of the vendor's flags `tengu_noble_dove` and `tengu_groovy_cook` is on, both default off, and `CLAUDE_CODE_RESUME_CACHE_WARM` only turns it off | withdrawn; in | withdrawn | agent's call |
| D15 | R10, R22 and R24 say what 2.1.347 and 2.1.354 changed (product-parity/D50). R10 keeps its deviation: the reference shows a notice and goes on, and Ryuzi refuses the second writer (ADR 0010) | follow the changelog; stay on 2.1.337 | follow the changelog | agent's call |
| D16 | The warnings of a journal that cannot be written are a requirement of their own (R43). Ryuzi sends the prompt, as the reference does (product-parity/D3), where it refuses the prompt today; only a Session that another process owns is still refused (ADR 0010) | send and warn; refuse the prompt and say why | send and warn | agent's call |
| D17 | R2, R3, R4, R26 and R35 name parts of the reference that the first reading of 2.1.337 had left out: a background Session at `--continue`, a title or a search text, when the cleanup does not run, and how a Session gets its pull request | in these rows; rows of their own | in these rows | agent's call |
| D18 | R22 also says what 2.1.341 and 2.1.349 changed: a rewind stops the background commands of the removed messages, and typed text closes the menu. R30 names print mode, where the reference runs `/recap` too (2027-01-01, product-parity/D50) | follow the changelog and the code; leave the rows | follow them | agent's call |

## Left to the builder

- The wording of the gaps in `ledger.md`.
- How the family's tickets group the rows (ticket 30).

## Out of scope

- The record shapes of F01 and the keybinding actions of F02 named under "Notes on rows".
- The environment message of a reopen from another directory: F07.
- Model and Provider of a reopened Session and history-transfer consent: F04.
- Ryuzi-only options (`--account`, `--yolo`): their families own them.

## Open questions

None.

## Links

- Root spec: [product-parity](../2026-12-17-product-parity/spec.md)
- Ledger: [ledger.md](ledger.md); surface list: [research/surface.md](research/surface.md)
- Register part: [research/register.md](research/register.md)
- ADRs: [0007](../../adr/0007-no-model-request-before-a-submitted-prompt.md), [0010](../../adr/0010-credentials-rejected-prompts-headless-consent-and-journal.md), [0013](../../adr/0013-command-records-are-not-turns.md), [0027](../../adr/0027-record-fork-ancestry-as-the-comparator-does.md), [0049](../../adr/0049-report-a-reopened-sessions-running-token-counts.md), [0054](../../adr/0054-mask-known-credentials-in-new-session-records.md)
