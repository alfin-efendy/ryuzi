# C07: Characterize Workspace context

ID: C07

Status: ready-for-agent

Milestone: M0

Families: F07

Seams: S3, S4

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: pending

Blocked by: none. [D0](../../../plans/README.md) is Approved.

## Measurement

Vary one context source, attachment or root, then inspect or compact.

- [x] Compare authorized input and resulting request, including omitted sources; identify instruction-filename differences explicitly. Each entry below names the files present, the request blocks they produced and the files that were not sent. The instruction-filename difference is stated in entry 1 and in each fixture's `ryuziDifference`.
- [x] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.

Wave 5 assignments, measured as entries 1 to 7:

- [x] Print, piped, mock: a workspace `CLAUDE.md` alone, `AGENTS.md` alone, and both; the instruction-filename difference for Ryuzi ([ADR 0001](../../../docs/adr/0001-parity-contract.md)): entry 1.
- [x] Print, piped: `CLAUDE.md` in the workspace's parent (below the per-run home) and in a child folder, `CLAUDE.local.md`, and a user `CLAUDE.md` in the per-run profile; negative path `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1`: entry 2.
- [x] Print, piped: `@path` imports inside `CLAUDE.md` (relative, a missing target, nested depth), and `.claude/rules/*.md`: entry 3.
- [x] Print, piped: the environment context for a git and a non-git workspace, and `--add-dir <dir>` with its own `CLAUDE.md`: entry 4.
- [x] Print, piped: an `@file` mention in the prompt argument for a workspace text file, a file outside the workspace, a binary file, an oversized file and a missing file: entry 5.
- [x] Interactive, conhost 120x40: `/memory` and `/context`: entry 6.
- [x] Interactive, conhost 120x40, mock: `/compact` and `/compact <instructions>` after two turns: entry 7.

### Probe conditions

All entries share these conditions unless an entry says otherwise.

- Comparator: the pinned build, its SHA-256 checked before the first and after the last probe of every batch; it matched each time.
- Directories: each run gets a fresh probe root under a dedicated probe directory outside the account's home directory. Before each batch the runner confirmed that no `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git` exists between the probe directory and the drive root. The probe root is the per-run home: `HOME` and `USERPROFILE` point at it, and the profile override (`CLAUDE_CONFIG_DIR`), app data, local app data, `TEMP` and `TMP` are folders inside it. The workspace is `{home}\ws` (the home directory is its parent) or `{home}\proj\ws` where the case needs a parent below the home directory. Entry 4's repository is created by the run inside its own probe root.
- Environment: built from scratch, with no inherited provider or session variable. `PATH` holds the Windows system directories only (entry 4 adds the Git for Windows command directory; interactive runs add Wbem and Windows PowerShell). A dummy `sk-ant-api03-…` key of 68 characters, the base URL at [mock-provider](../../../tools/mock-provider/README.md) on loopback, `DISABLE_TELEMETRY`, `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC` and `DISABLE_AUTOUPDATER` set to 1, `NO_PROXY=127.0.0.1,localhost`, `NO_COLOR=1`, and `HTTPS_PROXY` and `HTTP_PROXY` at the node's assigned loopback port on `127.0.0.1`. Before each run the runner waited until nothing had listened there, then polled the port until the run ended; no poll saw a listener.
- Print runs: piped, stdin at end of file, no `.claude.json` seeded (untrusted workspace). The mock replies `Mock reply.`; entries 2 and 3 queue one streamed `Read` `tool_use` turn with `--queue-events`.
- Interactive runs: [conpty-capture](../../../tools/conpty-capture/README.md) at 120x40 on conhost, `WT_SESSION` set. The profile is seeded with completed onboarding, the key's last 20 characters approved and the workspace trusted; the official marketplace auto-install is off. Entry 7's mock answers `claude-opus-5-5` with a plan of four replies (`--target-model`, `--respond`).
- Instruction text: every instruction file holds probe text only, one line `C07 probe marker {tag}: this line is probe-owned instruction text.` and, for import cases, literal import lines. Fixtures record placement and this text; the comparator's system prompt, reminder wording and other bundled text are not recorded.
- Runs: every case ran twice (runs 1 and 2) in fresh probe roots, and the runs agreed after normalizing paths, UUIDs, hashes, clock times, the spinner verb and the arrival order of concurrent count-token requests. The temporary directory's file-watch probe is a transient file and is not compared ([ADR 0015](../../../docs/adr/0015-compare-persistent-files-not-transient-ones.md)).
- Fix round: after a verifier found the `Read` `tool_result` of entries 2 and 3 misrecorded, the two queued-`Read` cases ran twice more under the same conditions, in a new label directory of the probe directory, into evidence `c09808f9-7405-4b7d-afeb-bf4a83599111`. In a second fix round, after a verifier found request forms of entry 7 misrecorded, both `/compact` cases ran twice more under the same conditions, in another label directory of the probe directory, into evidence `ce01a9d6-e3a3-4895-937a-834aa0173b9c`. The other cases were not re-run.
- Cleanup and hygiene: no run created or removed a Windows Credential Manager entry (target names compared before and after; 41 each time), no process was left behind and the probe roots were removed; each capture's `result.json` keeps the listing of what its run left. Copied profile files in the interactive captures held the machine host name, replaced by `<host>`. No capture holds the account name, the account's home path or real-profile content: every instruction source in every request lies inside the probe directory. The dummy keys are masked in every capture file, keeping prefix and length. Each capture directory's `REDACTIONS.md` lists its changes, and each evidence ID's `_driver/` holds the driver and analysis scripts and the batch log.

### Entries

1. **Instruction file names, print.** [instruction-files-print](../../../fixtures/context/instruction-files-print.json), evidence `92eb33a5-f854-4a0f-bd16-fde1c0cbf277`.
   - Invocation: `-p "Reply with one line."` in an untrusted workspace with eight layouts.
   - Observed: the request's first user message starts with one instructions reminder listing each loaded file as `Contents of {absolute path} ({label}):` followed by its text, then the attribution reminder and the prompt. A workspace `CLAUDE.md` alone and an `AGENTS.md` alone produce the same block, label and placement. With both, only `CLAUDE.md` is sent. `AGENTS.md` in the parent and in the workspace are both sent, parent first; `AGENTS.md` in the parent with `CLAUDE.md` in the workspace sends only `CLAUDE.md`. `.claude\AGENTS.md` alone is sent. An `@path` import inside `AGENTS.md` is expanded. One request, exit 0, stdout `Mock reply.`, stderr empty; the workspace is unchanged and the profile gains the same entries in every case, among them a store file for the built-in AGENTS.md plugin.
   - Negative path: `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1` removes the block, `AGENTS.md` included.
   - Instruction-filename difference: Ryuzi reads project instructions only from `AGENTS.md` ([ADR 0001](../../../docs/adr/0001-parity-contract.md)). The comparator reads `CLAUDE.md` and falls back to `AGENTS.md` only when no `CLAUDE.md`, `.claude/CLAUDE.md` or `CLAUDE.local.md` exists anywhere on the walk. Where both exist, the comparator's source is `CLAUDE.md` and Ryuzi's is `AGENTS.md`; placement, path form and text are the comparison. `CLAUDE.local.md`, `.claude/CLAUDE.md` and `.claude/rules/` have no Ryuzi counterpart, and Ryuzi never reads `.claude/` ([ADR 0005](../../../docs/adr/0005-project-settings-under-ryuzi-directory.md)).
2. **Ancestor, child, local and user files, print.** [ancestor-local-user-print](../../../fixtures/context/ancestor-local-user-print.json), evidence `4f25f667-5eee-4b0e-86f6-08871f62d087`.
   - Preconditions: workspace `{home}\proj\ws`; `CLAUDE.md` in `{home}\proj`, in the workspace and in `child\`; `CLAUDE.local.md` in the workspace; `CLAUDE.md` in the profile directory.
   - Observed: the sources load in the order user, parent, workspace, local, labelled user, project, project and local. The child folder's file is not in the first request. After a queued `Read` of `child\notes.txt`, the second request carries the tool result followed by a reminder with the child's `CLAUDE.md` (path, no label); the first user message is unchanged. The `tool_result` has the members `tool_use_id`, `type` and `content` in that order, with no `is_error`; the first version of the fixture had added `is_error` false and another order. Re-measured in `c09808f9-7405-4b7d-afeb-bf4a83599111` (two runs), which agrees with every other expectation of the case. A user-level `AGENTS.md` in the profile is not read, with or without a user `CLAUDE.md` beside it (measured as an input to a decision).
   - Negative path: `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1` removes every source, user and local included.
3. **Imports and rules, print.** [imports-and-rules-print](../../../fixtures/context/imports-and-rules-print.json), evidence `fef47f7f-ed6b-4bdc-a1fd-32b359dc12e0`.
   - Observed: the importing file is sent unchanged, import lines included, and each imported file follows as its own source in the order of appearance. A chain loads to import depth 4; the file at depth 5 is not loaded. `.claude\rules\*.md`, subfolders included, load as project sources; within one directory the order is `CLAUDE.md`, `.claude\CLAUDE.md`, rules, `CLAUDE.local.md`. A rule with `paths` front matter is not loaded at start; after a queued `Read` of a matching file it is attached after the tool result without its front matter. As in entry 2, the `tool_result` has the members `tool_use_id`, `type` and `content` in that order, with no `is_error` (corrected from the first version); re-measured in `c09808f9-7405-4b7d-afeb-bf4a83599111` (two runs), which agrees with every other expectation of the case.
   - Negative path: a missing import target, an import in a code span, an import beyond depth 4 and a non-`.md` file in the rules folder are dropped with no notice anywhere; exit 0.
4. **Environment context, git and --add-dir, print.** [environment-git-add-dir-print](../../../fixtures/context/environment-git-add-dir-print.json), evidence `5ea4eda3-ec98-4a8a-a974-6ab334f578d7`.
   - Preconditions: git on `PATH`; for the repository case, one commit and one untracked file, repository-local user `C07 Probe`, no remote.
   - Observed: in a repository the first user block is a git context reminder with the current branch `master`, main branch `main`, git user `C07 Probe`, status `?? untracked.txt` and the one commit; the environment says `Is a git repository: true`. Outside a repository there is no such block and the environment says `false`. `--add-dir {home}\extra` adds `Additional working directories:` and the path to the environment, but its `CLAUDE.md` and `AGENTS.md` are not read; with `CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD=1` its `CLAUDE.md` is sent as a project source and its `AGENTS.md` still is not.
   - Negative path: the git block is absent, not empty, outside a repository.
5. **@file mentions in the prompt argument, print.** [file-mentions-print](../../../fixtures/context/file-mentions-print.json), evidence `8b847778-7190-4023-91b2-2abf081d9a09`.
   - Observed: a workspace text file is attached as two user messages: a reminder of a Read call with the absolute path, then a reminder with the numbered lines, followed by the attribution reminder and the unchanged prompt. A file outside the workspace (`@..\outside.txt`) is attached the same way with its absolute path and no prompt. A 300042-byte file (3798 lines of 79 bytes) is not attached; a notice naming the file and `293KB` is prepended to the system-role message.
   - Negative path: a `.bin` file of 1024 bytes and a missing file attach nothing and give no notice; exit 0, stderr empty.
6. **/memory and /context, interactive.** [memory-and-context-120x40](../../../fixtures/context/memory-and-context-120x40.json), evidence `e2a6ae34-a237-4015-a9b8-67ca9c51773d`.
   - Invocation: after the composer, `/memory`, Enter, Down, Esc, `/context`, Enter, Esc, `/context all`, Enter, then Ctrl+C twice; two layouts (all `CLAUDE.md` sources of entry 2 plus a rule, and `AGENTS.md` alone).
   - Observed: the memory dialog lists `Auto-memory on`, a `User instructions` row (`Saved in ~/profile/CLAUDE.md`), the parent's file, a `Project instructions` row (`Saved in ./CLAUDE.md`), the rule, `CLAUDE.local.md` and `Open auto-memory folder`; with `AGENTS.md` alone it adds an `AGENTS.md` row above the two instruction rows, which still name `CLAUDE.md`. Esc prints `Closed memory`. `/context` shows the usage grid, categories and `5 memory files · 13 skills` (`1 memory file` with `AGENTS.md`); `/context all` lists the memory files in load order with their counts. `/memory` sends nothing. `/context` sends 32 (28 with `AGENTS.md`) concurrent `count_tokens` requests, one of them per memory file with exactly the file's text, and `/context all` one more; no Messages request. Exit 0.
   - Negative path: the child folder's `CLAUDE.md` is neither listed nor counted; Esc changes nothing.
7. **/compact, interactive.** [compact-120x40](../../../fixtures/context/compact-120x40.json), evidence `4386c10c-cd58-41ab-8ee8-927a7fe0c736`.
   - Invocation: two prompts, then `/compact` or `/compact Keep C07 probe instruction text.`, then a third prompt and Ctrl+C twice.
   - Observed: `/compact` prints `Compacted (ctrl+o to see full summary)` below the command row and leaves the earlier turns on screen. It sends one streamed request to the active model with the whole conversation, tools included, and the bundled compaction instructions as the last user message; the given instructions appear once in that message. The transcript gains a `compact_boundary` entry, a summary entry, and the caveat, command and output entries; earlier entries stay. The next request starts with the summary message, which holds the reply's `<summary>` text and names the transcript path, then an empty system-role message, the last reply before compaction (`Reply two.`), and a user message with the instructions reminder, the attribution reminder, the `/compact` records and the new prompt. The earlier prompts and replies and the reply's analysis section are not sent. 7 requests; exit 0. Request forms as sent: the compaction request repeats the second prompt as a plain string, where the second prompt's own request sent a block list with `cache_control`; in the next request the caveat, command-record and stdout blocks each end with one LF, which their transcript entries do not have. Earlier versions of the fixture missed both; re-measured in `ce01a9d6-e3a3-4895-937a-834aa0173b9c` (two runs per case), which agrees with the main evidence, a verifier's runs and every other expectation of the entry.
   - Negative path: no session-naming request accompanies `/compact`. Failed or interrupted compaction is not measured.

### Decision inputs

These are not decided here; each names the measured behavior it depends on.

- Ryuzi's user-level instructions file: the comparator reads `CLAUDE.md` in its profile directory and ignores an `AGENTS.md` there (entry 2); ADR 0001 speaks only of project instructions.
- Whether Ryuzi mirrors the comparator's `AGENTS.md` behavior beyond the workspace file: ancestors (entry 1), a child folder's file after a read (entry 2's `CLAUDE.md` behavior), an alternate location under `.ryuzi/` (entry 1's `.claude\AGENTS.md`), `@path` imports and their depth limit (entries 1 and 3), and an added directory's file with its gate variable (entry 4).
- A counterpart of `CLAUDE_CODE_DISABLE_CLAUDE_MDS` and `CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD` in the `RYUZI_` namespace ([ADR 0004](../../../docs/adr/0004-own-profile-and-environment-namespace.md)).
- [ADR 0007](../../../docs/adr/0007-no-model-request-before-a-submitted-prompt.md) says slash-command input never triggers a model request. The comparator's `/context` sends `count_tokens` requests carrying the instruction files' text (entry 6), and `/compact` sends the conversation to the active model (entry 7).
- [ADR 0013](../../../docs/adr/0013-command-records-are-not-turns.md) covers only `/login` and `/model`. The comparator sends `/memory`, `/context` and `/compact` records and outputs as history (entries 6 and 7).
- Whether Ryuzi attaches a file outside the workspace from a prompt mention without asking, as the comparator does in an untrusted print run (entry 5).

## Blocked

Nothing in this wave is blocked.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
