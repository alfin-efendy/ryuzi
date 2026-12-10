# P21: Read or search permitted files

ID: P21

Status: ready-for-agent

Milestone: M4

Families: F07, F08

Seams: S3, S4

Requires gates: D0, M2

Predecessors: P20

Clearance: recorded

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P20: Approve or deny a particular Action](34-approve-or-deny-a-particular-action.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). P20 passed its checks on p20/w9-p20-tool-loop-approvals (evidence e20af053-5856-47e6-981e-a18ebb91feaa), which this cycle builds on; its integration is pending with the owner. Wave 9's clearances cover only the entries their files name, each with its narrowed and unverified parts: [P21.json](../clearances/P21.json) (Read in print mode and the Read rows of the transcript), [P21-grep.json](../clearances/P21-grep.json) (Grep), [P21-glob.json](../clearances/P21-glob.json) (Glob), [P21-workspace-boundary.json](../clearances/P21-workspace-boundary.json) (a read outside the workspace, `--add-dir`, `permissions.additionalDirectories` and the Read rule forms, print mode) and [P21-read-prompt.json](../clearances/P21-read-prompt.json) (the interactive Read prompt). Every other P21 entry stays blocked on its own clearance.

## Delivery

- [ ] Per operation, compare results in an allowed root with a denied or missing target. Neither an indirect path nor tool output expands the allowed workspace.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C07](07-characterize-workspace-context.md), [C08](08-characterize-action-authorization.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P20](34-approve-or-deny-a-particular-action.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-10, wave 9 (workflow under owner delegation), on p21/w9-p21-read-grep-glob, built on p20/w9-p20-tool-loop-approvals at f650096, where P20 passed its checks (evidence e20af053-5856-47e6-981e-a18ebb91feaa; its integration is pending with the owner). `main` at c6633a9 was already an ancestor, so the merge of `main` changed nothing.
  - Eligibility: D0 is Approved; ADR 0029 rules out the M2 gate's Status; the predecessor and additional prerequisite P20 passed on this base; each entry's contract is a fixture on this base: C07's read-tool-results-print, grep-tool-results-print and glob-tool-results-print, C08's read-outside-workspace-print, read-outside-add-dir-print and read-outside-prompt-120x40, and C09's additional-directories-print, permission-rule-forms-print (its Read groups) and webfetch-read-ask-prompt-120x40 (its Read cases). The notice's wrap by length comes from this wave's re-verification (c08/w9-reverify-read-outside-lengths at 6096c0a, evidence dd270c56-1208-4a1c-baf2-d13137a95d93), not on this base; P21's own differential measured it at 61 characters. Five clearances recorded: [P21.json](../clearances/P21.json), [P21-grep.json](../clearances/P21-grep.json), [P21-glob.json](../clearances/P21-glob.json), [P21-workspace-boundary.json](../clearances/P21-workspace-boundary.json) and [P21-read-prompt.json](../clearances/P21-read-prompt.json).
  - Tests first in 3acf2c1. At that commit `cargo test --test tool_loop` failed 6 of the 8 tests it names, for the expected reasons: Glob and Grep were not offered (the Read, Grep and P20's own Bash cases), Glob's result was refused as an unknown tool, and `--add-dir` was an unsupported invocation. The five shell tests failed on the Read rows, the Read prompt and the offered tools. print_read_outside_the_workspace_is_denied_without_a_prompt and print_read_rule_forms_decide_as_measured passed already: P20's code decided a Read (P20-settings-rules.json, narrowed.readForms), and they pin it.
  - Implementation: 7f30b7c runs Read (offset, limit, the empty-file reminder, a picture as an image block, the directory and missing-file errors), Grep and Glob in Ryuzi's own process with ripgrep's libraries `regex` and `ignore` (no external rg), offers the six tools in the comparator's order with its input keys and types, takes `--add-dir` and `permissions.additionalDirectories` as working directories with the untrusted project notice, judges a read inside a working directory by where a link or junction leads as well, and gives the interactive Read its rows, prompt and choices (the folder for the Session, acceptEdits for an ask rule). d010e65 asks about each `--add-dir` folder before the composer opens and notes the folders left out under the header. 0bb1ed8 leaves 'Starting without {folder}…' on the main screen after a decline, which the differential found.
  - Dependencies: `regex` 1.13.2 and `ignore` 0.4.35, with `globset`, `walkdir` and their own dependencies (MIT or Unlicense). They are the libraries the comparator's embedded ripgrep 14.1 is built from, so the syntax, ignore rules, file types, glob semantics and error texts are ripgrep's own. THIRD_PARTY_NOTICES.md lists ripgrep under "Behavior matched".
  - Differential, evidence `f717eba1-e3bd-4662-8e9b-5f3fdc40570e` (one run per side; the comparator's sha256 checked before and after each batch; refusing logger on 127.0.0.1:19270; git egress guard with no stub line; 41 Credential Manager targets before and after, none added or removed):
    - Batch b1 checked d010e65 (79 print cases): all 79 match. That is every case of the seven print fixtures (6 Read, 9 Grep, 5 Glob, 2 outside reads, 2 `--add-dir`, 17 additional directories, 12 Read rule forms) and 26 observations outside them (Read rx1 to rx4, Grep gx1 to gx15, Glob lx1 to lx5, and a Glob and a Grep under a Read deny rule). Glob's and Grep's input schemas match the comparator's key for key; its Read adds `pages` and `allow_large` (P21.json, narrowed.schema).
    - Batch i1 checked d010e65 (10 interactive cases at 120x40). The outside Read's steps, Esc, read-outside-yes, -session, -no and read-user-ask-yes match on every row at every step, apart from the composer's footer row, which P20's base does not draw; their main requests and files match. read-user-ask-accept-edits matches except the comparator's unsettled frame right after Enter ('  Waiting for permission…'). The `--add-dir` cases match except the dialog's paragraph, which ADR 0003's layout rule re-wraps around Ryuzi's name, the comparator's first dialog frame without its pointer, and the main screen's 'Starting without {folder}…' line, which 0bb1ed8 adds.
    - Batch i2 checked 0bb1ed8's tree, running e13-adddir-no and e13-adddir-no-wrap-len again: the line now matches. The notice takes one row at 52 characters and wraps after 'add a' at 61, with '  directory' on row 6, on both sides.
  - Checks at 0bb1ed8: `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` are clean, and `cargo test --locked` gives 490 passed, 0 failed, 82 ignored, with `RYUZI_TEST_ROOT`, `TEMP` and `TMP` under the probe folder. Under the serial lock (21:14 to 21:48, logs/lanes.log of the evidence) every ignored lane passes except one timed check: terminal_shell 13, terminal_model 5, terminal_access 7, terminal_default_renderer 13, terminal_discovery 15, terminal_exit 6, terminal_help 11 and terminal_live 1 (the live Ollama shell, S6), and the live Ollama lanes stream_json 2 and print 1. terminal_composer passed 7 of 8: lone_esc_hold_and_meta_pairs drew a draft 32 ms after its write against its 20 ms bound, a timed P03 check of code this branch does not change (P20's fix rounds saw this lane's timed checks miss once and pass when rerun alone). The rerun alone under the lock was waiting for another node's lock when this was recorded (logs/lane-composer-2.log).
  - Measurement items raised in this record commit: four for C07 (Read, Grep and Glob beyond their fixtures, and the searches under a Read deny rule), three for C08 (the add-directory dialog's other paths and the 'Starting without' line, Glob and Grep prompts outside the workspace, and the ask rule's 'Waiting for permission…' frame), and two for C09 (`additionalDirectories` interactively, and in an untracked versus git-tracked local file).
  - Unverified, with reasons in the clearances: Read's `pages` and `allow_large`, its size and line limits, PDFs, notebooks, other pictures and suggestions; content mode's file order beyond the measured case, binary and UTF-16 files, `multiline` and Grep's alias inputs; Glob's pattern rewrite and equal modification times; a git-tracked local settings file in an untrusted workspace; the indirect-path rule against the comparator (checked with effects in memory only); Edit, Write and Bash in an added directory; system/init's `additional_directories`; stream-json records of Read, Grep and Glob; Glob and Grep transcript rows and prompts; the amend hint and the composer footer (P20's); Esc, Ctrl+C, two folders, a missing folder and a folder inside the workspace on the add-directory dialog; `additionalDirectories` interactively; the session-title requests (as on P20's base); and the unsettled frames.
  - Delivery: both boxes stay open. For Read, Grep and Glob, the results in an allowed root were compared with denied targets (outside the workspace, Read deny rules) and missing ones (r6, gx14, lx5). Nothing a tool returns adds a working directory. An indirect path's rule is checked only in memory. The cleared entries and their negative paths were compared at S1 to S4.
  - Integrated stays pending; integration, the Integrated line and the gate Status cells are the Integrate phase's.
