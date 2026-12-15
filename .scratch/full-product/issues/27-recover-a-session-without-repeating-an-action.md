# P13: Recover a Session without repeating an Action

ID: P13

Status: ready-for-agent

Milestone: M3

Families: F06

Seams: S4

Requires gates: D0, M1, M2

Predecessors: none

Clearance: recorded

Integrated: 0337d40c77f0315127c6b93f08745a56d4a18186 for P13's six clearances (P13, P13-reopen-unknown-outcome, P13-torn-record, P13-exclusive-writer, P13-reopen-paths, and P13-esc-and-reopen as partial: Esc during a held stream is not built), each with the rows its clearance narrows. Pending: Esc during a held stream; `modelUsage` on reopen and a resume from another directory (D47, ruled parity by ADRs 0049 and 0048 on 2026-12-12; each waits for its C06 fixture); the shell's refusal of a second writer, read from code only, and its order against the trust dialog (ADR 0010's owner edit of 2026-12-12, which keeps the refusal); `narrowed.routeOnReopen`'s premise that only the Anthropic Provider is reachable, which no longer holds since P09 (wave 9 report, finding 2e); the `<session>.lock` left after a Ctrl+Break kill (finding 2f); the 'Resume this session with:' rows and a Provider-qualified Model per Turn (P14); and every other entry.

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). Wave 9's six entries are cleared under owner delegation (2026-12-09) against C06's wave 5 and wave 8 fixtures and ADRs 0010, 0015 and 0027: [durable records](../clearances/P13.json), [reopen with the outcome unknown](../clearances/P13-reopen-unknown-outcome.json), [a torn last record](../clearances/P13-torn-record.json), [the exclusive writer](../clearances/P13-exclusive-writer.json), [Esc and reopen](../clearances/P13-esc-and-reopen.json) (its tool-call half; the held-stream half is unverified) and [the reopen paths](../clearances/P13-reopen-paths.json). The branch builds on P20 (`p20/w9-p20-tool-loop-approvals`), whose integration is pending with the owner.

## Delivery

- [x] Define when a durable start/result is recorded and how exclusive ownership changes. With a counted harmless effect, terminate between start and result. Reopen with the valid prefix and outcome unknown; no automatic replay. A stale writer cannot append.
- [x] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.
- [ ] Open (wave 9 fix round 1, 2026-12-12; lane TIP-tools, evidence `a75c6c38-89e8-4545-ad7d-9918c8819caf`), ruled 2026-12-12 by [ADR 0049](../../../docs/adr/0049-report-a-reopened-sessions-running-token-counts.md) (D47): a reopened or continued Session's JSON result reports in `modelUsage` the Session's running token counts per Model, restored from the last valid usage record of the journal. That record is a new Ryuzi record kind, written when a run completes a Turn; a killed Turn writes none, and a fork carries its parent's. `usage` stays this Turn's, and the cost stays 0. Narrowed until then as `modelUsage` in [P13-reopen-unknown-outcome.json](../clearances/P13-reopen-unknown-outcome.json), [P13-reopen-paths.json](../clearances/P13-reopen-paths.json) and [P13-torn-record.json](../clearances/P13-torn-record.json). The restored entry's key order waits for C06's Measurement item.
- [ ] Open (wave 9 fix round 1, 2026-12-12; same lane), ruled 2026-12-12 by [ADR 0048](../../../docs/adr/0048-announce-a-changed-working-directory-with-the-comparators-update.md) (D47): a reopen from another directory sends the Session's first environment message unchanged, then appends and journals the comparator's `# Environment update` with ` - Primary working directory: {new} (was {old})`, in its place and with its cache marker. The journal gains Ryuzi record kinds for the Session's environment at creation and for each update ([P13-reopen-paths.json](../clearances/P13-reopen-paths.json), `narrowed.directoryChange`). No implementation clears it before C06's fixture records the text, its place and its persistence.
- [ ] [ADR 0010](../../../docs/adr/0010-credentials-rejected-prompts-headless-consent-and-journal.md)'s owner edit of 2026-12-12: test the shell's refusal of a second writer for `--continue` and `--resume`, which is read from code only ([P13-exclusive-writer.json](../clearances/P13-exclusive-writer.json), `unverified.shellRefusal`).
- [ ] The same owner edit: settle the shell refusal's order against the trust dialog once C06 records `--resume` of an ID that does not exist in a trusted and in an untrusted Workspace. Until then `main`'s order stays: the refusal before the console opens (`unverified.trustOrder`).

Contract tracks: [C06](06-characterize-session-lifecycle.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M2; writer-handoff and crash contract before format freeze.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-10, wave 9 (workflow under owner delegation), on `p13/w9-p13-recover-without-repeat`, built on `p20/w9-p20-tool-loop-approvals` at `f650096` (P20's integration is pending with the owner; `main` at `c6633a9` was already its ancestor). Tests first at `f29211d` (`tests/sessions.rs`, failing as expected: no journal, and `-c`/`--resume` refused as unsupported); the journal, reopening, the exclusive writer and the reopen paths at `1a50458`; the lock-removal retry at `2d87237`; the tool-use interruption kept without its LF at `5fe7404`, after the differential found it.
  - Checks at `5fe7404`: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass (382 unit tests; `cli_*` 28, `print` 27, `sessions` 8, `stream_json` 21, `tool_loop` 17). The print and stream-json tests that asserted an untouched profile now set aside exactly one Session journal (`tests/common/mod.rs`, `without_journal`), print-create's contract. Pseudo-console lane (`-- --ignored`, one test at a time): `terminal_access` 7, `terminal_composer` 8 and `terminal_default_renderer` 13 passed on the working tree that became `1a50458`; the run held the serial lock until another node took it as stale, and was stopped then. `terminal_discovery`, `terminal_exit`, `terminal_help`, `terminal_model` and `terminal_shell` reran at `5fe7404` under the lock and passed: 15, 6, 11, 5 and 13 tests.
  - Differential, evidence `3cc1f419-b4cc-491a-b920-69a12d728110`, one run per side under the probe discipline (the comparator's pin checked before and after; refusing proxy at the node's assigned port with nothing listening; the git egress stub logged nothing; 41 Credential Manager targets unchanged). Print batches `print-b1` at `1a50458` and `print-b3` at `5fe7404`, with `print-b2` at `1a50458` for the overlapping writers: create, continue, resume and its four refusals, the two fresh-profile refusals, both killed-Action orders and the four torn cases match in exit status, stderr bytes, the JSON result, session naming, request messages, the counted effect and the kept prefix and torn bytes; the concurrent writers differ as ADR 0010 decides. Interactive batches `tty-b1` at `2d87237` and `tty-b2` at `5fe7404` (killtty, and esctool's tool-call half): the reopened screens match on rows 5 to 34 and the requests match; `tty-b1` found the interruption marker's LF, fixed in `5fe7404`. The clearances record each case and what differs as narrowed.
  - Unverified or not delivered, with reasons in the clearances: Esc during a held stream (the shell's stream interrupt is not built on this base); the exit's 'Resume this session with:' rows (raised for P14); the Provider-qualified Model of each Turn in the journal, which keeping a reopened Session's route needs (P14's delivery item; no reopen can cross Providers in this build); the comparator's private records, `memory/` folder and global configuration; a waiting second writer instead of a refusal (an interpretation of ADR 0010 left for review); the live rows of launch 1 while the Action runs (P20's: its gerund turns only the first verb of 'Count and wait', and its command rows lack the elapsed time and line count). Raised for C06 as an open Measurement item: the reopened form of a call refused at the prompt, print `-c` over a shell Session, and interactive `--resume` of an unknown UUID.
- 2026-12-09 (wave 9; checked and recorded on 2026-12-10), workflow under owner delegation: verified delivery of P13's six clearances on `p13/w9-p13-recover-without-repeat` at `92fda677c4b9570d670addb0ae1a11f30d2d26c6`. Its code is `5fe7404c83de16a043c75fc2123e751d06e9c0a9`: `56ae650` and `92fda67` change only records. The branch builds on P20's `p20/w9-p20-tool-loop-approvals` at `f650096d91bd2c1c9064ebf80345a340a00c9dd9`, whose integration is pending with the owner; `main` at `c6633a913806814f6143ef24ccdff1bf1ce1113e` is its ancestor. The Parity, Standards and Spec checks of this workflow passed:
  - Parity matched all six entries and every regression case it ran (evidence `7ffa31a5-1336-415a-b391-2c3283805a6e`, a check of `92fda67`).
  - Standards and Spec each approved `92fda67` (code `5fe7404`) with minor findings only. Neither names an evidence ID: neither ran a probe or created an evidence directory.

  This is not integration.
  - Delivery: both boxes are now checked.
    - The first box was compared and matched:
      - the durable start and result records of an Action and their order on disk;
      - the kill between an Action's start and its result, with a counted harmless effect: counter.txt keeps one line after every step;
      - the reopen with the valid prefix and the outcome unknown, with no automatic replay, in print mode in both orders and in the shell at 120x40;
      - a torn last record.

      Exclusive ownership was checked three ways:
      - A dead writer's lock is taken over: the kill leaves Ryuzi's lock, and it is gone after the reopening run exits cleanly.
      - A second writer while the first is live is refused. This is the deliberate difference ADR 0010 decides; the comparator runs both writers.
      - A stale writer cannot append after a handoff. Parity checked this black-box at HEAD; it has no comparator counterpart.
    - The second box was compared at S4 together with S1, S2 and S3, negative paths included:
      - `--resume` with an unknown or malformed value, in text and JSON output, with a profile and with a fresh one;
      - `--continue` with no shell Session, on screen, both in an empty project and with only print Sessions;
      - the refused second writer and the fenced stale writer.

      The conditions that were not tested are listed under Unverified below.
    - Not part of that claim: Esc during a held stream, the first half of [P13-esc-and-reopen.json](../clearances/P13-esc-and-reopen.json)'s entry. It is not delivered, because the shell's interrupt of a held stream is not built on this base. That entry is delivered in part (its tool-call half was compared and matched) and must be integrated as partial.
  - Entries compared and matched by Parity (`7ffa31a5`), one run per side. The comparator's sha256 `22c67de3...ae44a9a` was checked before the first probe, after the last comparator run and at the end. Batches: `print-b1` (264 of 264 checks), `print-b2` (24 of 24) and `tty-b1` (38 of 38, conpty-capture at 120x40), plus `fence`.
    - [P13.json](../clearances/P13.json):
      - create: exit 0, empty stderr, the same JSON result members and key order, and one request [user 'First prompt.']. A fresh UUID v4 names both the result and the journal, which sits under the project key. The journal has no BOM, no CR and a final LF. The message chain matches and the workspace is unchanged. Ryuzi's profile holds only `projects/{key}/{id}.jsonl` (the comparator's private entries are narrowed); temp holds `ryuzi/` where the comparator's holds `claude/` (ADR 0019).
      - The killed Action (kill_c and kill_r, step 1): the process was killed with TerminateProcess 1.5 s after counter.txt appeared. Neither side wrote to stdout or stderr. There was one request, the counter reads 'started', and the journal ends with an LF on the assistant tool_use `toolu_c06w8_000001` and holds no tool_result. The kill left the file unchanged.
    - [P13-reopen-unknown-outcome.json](../clearances/P13-reopen-unknown-outcome.json), print mode, both orders: steps 2 and 3 match in exit 0, empty stderr, the JSON result and S1.
      - The request messages match. The tool_result block is byte-equal, in the comparator's member order (type, content, is_error, tool_use_id).
      - The appended records match: the synthetic tool_result, the synthetic 'No response requested.', the prompt and the reply. The prefix before the kill is kept.
      - Step 3 adds no new synthetic record, and Ryuzi's lock is gone after a clean exit.

      In the shell (killtty, `--continue` at 120x40):
      - Rows 5-34 and 36-38 match after `--continue` and after 'Next prompt.', with the identity and completion row normalized. The requests match.
      - No request is sent before the prompt, the counter reads 'started' after both launches, launch 2 exits 0, the restored terminal modes match, and the journals match in content, order and chain.

      The `--continue` refusal with no shell Session ('No conversation found to continue' on row 0, cursor at row 1 column 0, exit 1, no request) matched in an empty project and with only print Sessions. The implementer had left that check unverified on screen.
    - [P13-torn-record.json](../clearances/P13-torn-record.json), cases tornT_c, tornG_c, tornT_r and tornG_r. Each side's own reply record was cut at its middle byte; in the G cases the cut is followed by 32 NULs and '#garbage tail, not JSON#'.
      - Steps 2 and 3 match in exit 0, empty stderr, S1 and the JSON result.
      - Step 2 sends [user 'First prompt.', assistant 'No response requested.', user 'Second prompt.']. Step 3 adds 'Reply two.' and 'Third prompt.'.
      - On both sides the torn bytes are kept and followed by an LF. The synthetic reply's parent is the last whole record before the tear, step 3 adds no new synthetic record, and no side file is left beside the journal.
    - [P13-exclusive-writer.json](../clearances/P13-exclusive-writer.json), `print-b2`: conc_resume and conc_continue, with a spawn gap of 15.5-23.7 ms. The batch was rerun with distinct mock message IDs, because in `print-b1` a shared one made the comparator merge records.
      - The comparator ran both writers to exit 0, sent two requests and left sibling branches, as its fixture records.
      - Ryuzi ran one writer to exit 0. It refused the other with exit 1, empty stdout and 'Error: Session {S1} is open in another Ryuzi process ({pid}). Wait for it to finish, or continue in that process.', sent one request and left no lock. The next `-c` sent exactly the owner's linear history.
      - The fence check at HEAD: after the held writer's lock was rewritten with another nonce, the writer appended nothing, sent no further request, kept the new owner's lock and exited 1 with 'ryuzi: the Session could not be recorded: this process no longer owns the Session'.
    - [P13-esc-and-reopen.json](../clearances/P13-esc-and-reopen.json), the tool-call half (esctool, 120x40):
      - The screens after `--continue`, after 'After continue.', after `--resume {S1}` and after 'After resume.' match on rows 5-34 and 36-38.
      - The three requests match, including the rejected tool_result and the marker in one user message, with no LF after a reopen on both sides. There is one 'No response requested.' and no new synthetic record in launch 3.
      - The exits are 0, and the journals match in content and chain.
    - [P13-reopen-paths.json](../clearances/P13-reopen-paths.json):
      - continue, 4 steps (ws-a, ws-a, ws-b, ws-a): exit, stderr, the JSON result, session naming (S1, S1, S2, S1), the request messages, which journals change, the workspaces and the final journal match.
      - resume, 7 steps: the exits, stdout, stderr and requests match.
      - The refusals each exit 1 with empty stdout and no request, in text and JSON output, and Ryuzi changed no file on any of them: 'No conversation found with session ID: {id}' for an unknown UUID, and the malformed-value refusal with 'claude' replaced by 'ryuzi'.
      - Step 7 from ws-b appends to the original `keyA/S1.jsonl` on both sides.
      - fresh_unknown and fresh_malformed: the same stderr, exit 1 and no request. Ryuzi leaves an empty profile and only `ryuzi/` in temp.
      - The comparator's working-directory system note on step 7 is narrowed.
      - The interactive `--resume` of an unknown UUID also matched. This is information only and in no fixture; C06's open Measurement item from `56ae650` queues it.
    - Narrowed, not compared:
      - rows 35 and 39 (timed rows);
      - the exit's 'Resume this session with:' rows (raised for P14). Because of them the comparator's cursor ends on row 3 and Ryuzi's on row 0.
      - the hidden composer cursor's column on row 39 (53 against 119). It follows the narrowed footer and appears in fresh Ryuzi launches too.
  - Regression (Parity, `7ffa31a5`). The branch changes 21 files under src/ against the P20 base, and 108 of the 130 clearances on main and the P20 base name one of them. Parity did not rerun all 108 against the comparator. It sampled them three ways (comparator, HEAD, and the P20 base `f650096`):
    - `reg-print`, 20 cases. P01: root version, unknown option and four near misses. P05: json-result, text, stdin-text, argument and stdin joined, no input, whitespace-only and an invalid output format. P08: stream-json output and input. P20: Bash denied by default, Bash allowed by `--allowedTools` (JSON and text), and Write in default mode and in acceptEdits.
      - HEAD matches the comparator in exit, stderr, stdout or JSON members and key order, stream-json record kinds and keys, request messages, tool_result blocks and the workspace. The comparator's system message is left out, as decided before P13.
      - HEAD equals the base except for the new journal. There is one journal per answered run, as the comparator writes its session file, and none on an input-check refusal, as on the comparator.
    - `reg-tty`, 17 of 17 checks: P20's esc-during-tool-call and bash-prompt-deny (with `--permission-mode default`) and P08's three-prompts.
      - The requests, tool_result blocks, transcript band, exit and workspace effects match the comparator.
      - The live marker after Esc keeps '[Request interrupted by user for tool use]\n' on all three sides, so `5fe7404` changed only the journal copy.
      - HEAD equals the base except for the new journal, whose message records match the comparator's.
    - `reg-git`: the git subfolder and worktree parts of the_mention_list_in_git_workspaces (git-subfolder-and-worktree-120x40, P04-mention-list-in-git), run on HEAD and the base in folders of the same shape. They are identical at every step (subfolder 20 steps, worktree 12) in rows, cursor and modes. The comparator was not rerun for these two parts: the base's agreement with it rests on P20's evidence `e20af053`.
  - Tests at `92fda67` (Parity):
    - cargo test --locked passes: 382 unit; cli_auth 4, cli_root 23, cli_version 1, print 27, sessions 8, stream_json 21, terminal_discovery 2, terminal_shell 1, tool_loop 17.
    - The live S6 lane against the shared Ollama server passes: print 1, stream_json 2, terminal_live 1.
    - The pseudo-console lane ran under the serial lock: terminal_access 7, terminal_composer 8, terminal_default_renderer 13, terminal_exit 6, terminal_help 11, terminal_model 5 and terminal_shell 13 pass. That closes Spec's finding that access, composer and default_renderer were not rerun at the final commit.
    - terminal_discovery passes 14 of 15. The 15th, the_mention_list_in_git_workspaces, stops at its own root-letter guard: Parity's folder name supplies 'a' and 'p'. Its first part (mention-list-git-commits) passed, and its other two parts are `reg-git` above. It was not rerun as a test from another root.
  - Commits:
    - Tests first in `f29211d`.
    - Implementation in `1a50458`: the journal, reopening, the exclusive writer and the reopen paths.
    - Fixes in `2d87237` (the lock-removal retry) and `5fe7404` (the tool-use interruption kept in the journal without its LF, found by the implementer's differential `tty-b1`).
    - Records in `56ae650` and `92fda67`.
    - The git note on `1a50458` carries the verified result. The commit that adds this comment records the delivery.
  - Checks of P13, each with the commit it checked:
    - Parity: `7ffa31a5-1336-415a-b391-2c3283805a6e` at `92fda67` (code `5fe7404`); matched.
    - Standards and Spec reviewed `92fda67` and name no evidence ID.
    - The implementer's own differential, `3cc1f419-b4cc-491a-b920-69a12d728110`: `print-b1` and `print-b2` at `1a50458`, `tty-b1` at `2d87237`, and `print-b3` and `tty-b2` at `5fe7404`.
  - Test first: Standards checked out the test-only commit `f29211d` in a temporary detached worktree and ran `cargo test --test sessions`. All 8 tests failed for behavioral reasons: no journal file, 'ryuzi: unsupported invocation' for `-c` and `--resume`, and no request reaching the mock. The unit tests came with the implementation commit `1a50458`, so they were not part of that check.
  - Checks at `92fda67`, besides Parity's:
    - Standards ran `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`, all passing: 382 unit; cli_* 28, print 27, sessions 8, stream_json 21, tool_loop 17. It used its own CARGO_TARGET_DIR, with RYUZI_TEST_ROOT, TEMP and TMP under the probe root. It did not run the pseudo-console lane.
    - Spec confirmed that all 20 fixture and ADR paths the clearances cite and all 9 evidence directories exist, and that the ticket's test counts match the files. Its scan of `3cc1f419` found no account or host name.
    - No tool under `tools/` changed.
  - Review findings, minor, none blocking, not changed in this cycle:
    - Standards and Spec: the `project_key` helper in tests/sessions.rs (lines 206-213) leaves out the 200-character cut and hash of `journal::project_key`. The sessions tests therefore depend on the length of RYUZI_TEST_ROOT, which the workflow's test rules forbid. Standards reproduced it at `92fda67`: with a 161-character root all 8 sessions tests fail. No current outcome changes, because cli_root::version_verbose_without_git_metadata already fails at that length (LNK1104). The suggested fix is to find the one journal by listing `projects/`.
    - Standards: `Recorder::prompt` (src/application/session.rs) empties `owed` before writing it. If one repair append fails in the shell and a later prompt records, the repairs are lost: the journal keeps a tool_use with no tool_result, followed by a prompt, and a later reopen sends an invalid history. Print mode is not affected.
    - Standards: `Conversation::record` (src/adapters/input/tui/conversation.rs) ignores write failures of the Turn's completion and of the tool-use interruption marker, unlike submit and run_turn.
    - Standards: after a failed shell Turn, `chat.fail()` drops the prompt and the added messages from the live history while the journal keeps them, so the next prompt in the same process sends a different history from the one a reopened Session sends. domain/session.rs still says 'a failed Turn's record is M3's'. No fixture covers this case. It is raised here for the owner; C06 does not carry it yet.
    - Standards, layering:
      - Opening and resuming a Session sits in src/adapters/input/session.rs, which calls the file journal directly, rather than in src/application/ behind the Session storage port. That port has only `append`, and P14's listing and pickers will need more.
      - `Opener` repeats `journal::Entrypoint`.
      - `journal::project_key` and `profile::project_key` share a name but mean different things.
      - Nits: `transcript()` compares result text with `REJECTED`; `Record::TurnEnded` stores a pre-formatted clock string; `repairs()` uses `unwrap_or_default() + 1` where the index is known.
    - Spec: [P13-torn-record.json](../clearances/P13-torn-record.json) says ADR 0010's 'reported as a damaged tail' 'is met by the kept, unparsable line'. Nothing in this build reports the damaged tail: print mode is silent, as the entry asks. The report is deferred to P14's delivery item and is listed below as not delivered. The clearance's wording is left for its next edit.
    - Spec: refusing a second writer, rather than waiting, is an interpretation of ADR 0010 part 4. The design supports it ('fails rather than waiting indefinitely'; 'Reject stale writers after handoff'). The refusal also applies to an interactive `--continue` or `--resume` through src/main.rs, which the clearance does not mention. It is left for the Decide phase to confirm, ideally with an ADR edit.
    - Spec: two implemented conditions are not stated as unverified in any clearance, and are listed under Unverified below:
      - The shell opens the Session, takes its lock and refuses before onboarding and trust run, while plans/interaction-contract.md orders trust before 'create or resume Session'.
      - Interactive `--resume <uuid>` opens a print-mode Session.
    - Spec: the conditions of P13-reopen-paths.json and P13-reopen-unknown-outcome.json state the shell's unknown-ID and `--continue` refusals on screen as cleared, while their narrowed sections call them unmeasured. Parity's comparison now backs both (the `--continue` refusal against its fixture; the unknown ID as information only). The wording is left for the clearances' next edit.
  - Finding for the owner (Parity): the_mention_list_in_git_workspaces (tests/terminal_discovery.rs) passes or stops depending on the letters of RYUZI_TEST_ROOT, against the workflow's test rules. It is already on main and not in P13's diff.
  - Conditions of `7ffa31a5`:
    - Isolation: fresh run directories under the probe root and a scrubbed environment.
    - Network: the refusing proxy at Parity's assigned port with nothing listening, and the git egress guard; the ssh stub logged nothing.
    - The serial lock was held for the pseudo-console lane.
    - Credential Manager had 41 target names, unchanged.
    - Redaction: three comparator shell snapshots containing its install path under the account's home were redacted (REDACTIONS.md). No real-profile content was found.
    - No process was left and the probe folder was removed.
  - Observed, not compared (`7ffa31a5`, one run per side): counter.txt appeared 1205 ms after launch on the comparator and 201 ms on Ryuzi.
  - Unverified or not delivered:
    - Esc during a held stream (the shell's stream interrupt is not built on this base).
    - The exit's 'Resume this session with:' and 'ryuzi --resume {S1}' rows (raised for P14), with the final cursor row they move; rows 35 and 39; the hidden composer cursor's column.
    - ADR 0010's report of a damaged tail (P14's delivery item).
    - The Provider-qualified Model of each Turn in the journal, which keeping a reopened Session's route needs (P14; no reopen can cross Providers in this build, ADR 0008).
    - A waiting second writer instead of a refusal (left for the Decide phase), and the refusal wording, which is Ryuzi's own.
    - The shell opening, locking and refusing a Session before onboarding and trust (the fixtures measure only seeded, trusted workspaces).
    - Interactive `--resume <uuid>` of a print-mode Session.
    - C06's open Measurement item: print `-c` over a shell Session; the reopened form of a call refused at the prompt ('No result recorded for 1 call', where the live transcript says 'Did not run 1 call'); interactive `--resume` of an unknown UUID against a fixture.
    - The live history after a failed shell Turn against the journal's.
    - Not mirrored: the comparator's private record kinds and counts, its `memory/` folder, its global configuration after a print run, and the working-directory system note.
    - Also unverified:
      - a project key over 200 characters, which uses Ryuzi's own hash;
      - `-c`/`--resume` with stream-json, and a non-UUID interactive `--resume`, which stay unsupported;
      - total_cost_usd, which stays 0 (ADR 0020);
      - the live rows of launch 1 while the Action runs (P20's);
      - sizes other than 120x40, color and Windows Terminal itself.
  - Integrated stays pending: integration into `main`, the Integrated line and the gate Status cells are left to the owner's Integrate phase.
- 2026-12-12, wave 9 fix round 1 (workflow under owner delegation), on `w9/tip`: lane TIP-tools (evidence `a75c6c38-89e8-4545-ad7d-9918c8819caf`) found three request differences when a Session is reopened:
  - `modelUsage` in the JSON result: the comparator reports the Session's running total, and Ryuzi this run's counts. It was already so at P13's head. Narrowed as `modelUsage` in [P13-reopen-unknown-outcome.json](../clearances/P13-reopen-unknown-outcome.json), [P13-reopen-paths.json](../clearances/P13-reopen-paths.json) and [P13-torn-record.json](../clearances/P13-torn-record.json). It is open in Delivery, because it needs a usage record in the journal.
  - A resume from another directory: once P16's environment message met P13's `--resume` in the merge, Ryuzi names the new directory, while the comparator keeps the first one and appends `# Environment update`. [P13-reopen-paths.json](../clearances/P13-reopen-paths.json)'s `narrowed.directoryChange` is restated, since its reason, 'no environment context in print mode yet', no longer holds. No clearance or ADR covers it, so it is open for Decide (Delivery).
  - Earlier typed prompts went as one text block where the comparator sends a string ([P16-system-field.json](../clearances/P16-system-field.json)). Fixed in `108f744`, so a reopened request's earlier prompts are strings.
  - Observations, outside this round: after a Ctrl+Break kill in print mode, Ryuzi's profile keeps `<session>.lock` next to the journal (lane TIP-print, evidence `a414516b-8060-4bc5-b9b8-b655d987048f`; recorded only). [P13-reopen-unknown-outcome.json](../clearances/P13-reopen-unknown-outcome.json)'s `narrowed.routeOnReopen` says the Anthropic adapter is the only Provider the build reaches; since P09, print mode and the shell also reach the OpenAI Provider, so a reopen can cross Providers while the journal still records no Provider-qualified Model per Turn (P14's item).
- 2026-12-12, wave 9 fix round 2 (workflow under owner delegation), on `w9/tip`, an observation of lane TIP-print's re-check of `52abc6b` (evidence `17b408ac-8e6d-41e4-b903-d1271ee1c4a3`), outside this round: the unit test `adapters::input::tui::tests::a_reopened_esc_interrupted_call_is_shown_as_live_and_closed_once` failed in every run between 13:48 and 13:59 (+07:00), its rows 8 to 10 empty after Esc, also when built from the base `4443b2d` and from `65851e3`, `88c9f12`, `f2f1a11` and `52abc6b`. From 14:00 it passed in every run (10 of 10 on `52abc6b`, 5 of 5 on `4443b2d`), and the full `cargo test --locked` passed. Its outcome depended on the machine's state, not on the fix commits; the trigger was not found. Worth checking the test for a timing assumption.
- 2026-12-12, integration under owner delegation: `w9/tip` (`e04a55f`), which carries `p13/w9-p13-recover-without-repeat` (`b8ee0f6`, verified at `92fda67`), the fix rounds on the tip and the [wave 9 report](../waves/w9.md), was merged into `main` with `--no-ff` as `0337d40c77f0315127c6b93f08745a56d4a18186`, without conflict; its tree equals `w9/tip`'s. The checks that the report's [Integration and gates](../waves/w9.md#integration-and-gates) section lists pass on that commit; the test below passed in that run.
  - Integrated: P13's six clearances, `P13-esc-and-reopen` as partial, as the `Integrated:` line above lists them. Evidence: P13's parity check `7ffa31a5-1336-415a-b391-2c3283805a6e` at `92fda67` (matched; Standards and Spec approved); lane TIP-tools `a75c6c38-89e8-4545-ad7d-9918c8819caf` at `4443b2d` (P13's print and tty cases, with the three request differences of fix round 1 fixed or narrowed as that comment says); TIP-print `a414516b-8060-4bc5-b9b8-b655d987048f` at `4443b2d` and `17b408ac-8e6d-41e4-b903-d1271ee1c4a3` at `52abc6b`, final verdict match. Fix round 2 cannot reach P13's tty cases, which `d516ab80-a258-475f-9de5-64206e1b7912` at `52a1d76` therefore did not rerun.
  - Correction to the comment above (wave 9 report, finding 1d): the cause of the unit test's outcome is the test's own wait, not the machine's state. Its second `wait` returns once the command row is drawn, which can come before the tick that reads `Event::Running`, so Esc withdraws the Turn instead of interrupting the call. Standards forced the failure with an inserted delay and proposed waiting for row 8 to end with the call's description. Not fixed in this merge; it stays a known flaky test until P13's next cycle applies that wait.
  - Pending, lane observations that no clearance states (findings 2e and 2f): `P13-reopen-unknown-outcome.json`'s `narrowed.routeOnReopen` premise, and the `<session>.lock` left after a Ctrl+Break kill (`a414516b`). Open decision D47 in the [delivery map](../../../plans/README.md) carries the resume from another directory and `modelUsage` on reopen; the delivery map's owner reviews carry the refused second writer.
  - Hygiene, for the owner (D9; finding 9): `7ffa31a5-…/driver/scan.py` keeps a list of three real-profile names. This integration did not change that directory.
  - Still pending: Delivery's open boxes and the node's unverified list above.
- 2026-12-12, after integration (orchestrator under owner delegation), on `main`: finding 1d of the wave 9 report is fixed in `d835b24283ecb5a69825ad41602f7fe44b1b6b81`. The unit test `a_reopened_esc_interrupted_call_is_shown_as_live_and_closed_once` now waits for row 8 to show the running call's title before it sends Esc, as the sibling test of the live interrupt does. Check: with a 50 ms delay inserted before `Event::Running` is sent, the old test failed 6 of 6 runs and the fixed test passed 6 of 6; without the delay it passed 10 of 10; `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` passed (651 passed, 0 failed, 111 ignored). No product code changed, and no comparator run was needed. The `Integrated:` line no longer lists the test as pending.
- 2026-12-12, owner rulings under delegation:
  - [ADR 0049](../../../docs/adr/0049-report-a-reopened-sessions-running-token-counts.md) and [ADR 0048](../../../docs/adr/0048-announce-a-changed-working-directory-with-the-comparators-update.md) settle D47 as parity: `modelUsage` on reopen, and a reopen from another directory. Each is restated as an open Delivery item above and waits for C06's Measurement item.
  - [ADR 0010](../../../docs/adr/0010-credentials-rejected-prompts-headless-consent-and-journal.md)'s owner edit answers the owner review: a second writer is refused, not made to wait, with Ryuzi's own line and exit 1 (a deliberate difference).
  - [P13-reopen-paths.json](../clearances/P13-reopen-paths.json)'s `narrowed.directoryChange` no longer calls the update "a kind Ryuzi does not send".
  - [P13-exclusive-writer.json](../clearances/P13-exclusive-writer.json)'s `narrowed.refusalWording` cites the owner edit. Its new `unverified` member lists the shell's refusal, read from code only, and the refusal's order against the trust dialog, each an unchecked Delivery item above.
  - No code changes.
- 2026-12-14, A reopened Session uses the Model of its last recorded prompt ahead of the settings when that Model is available, below `--model` and `ANTHROPIC_MODEL`. The reopen and launch contracts are in `fixtures/sessions/print-resume.json` and `fixtures/selection/env-model-120x40.json`. The comparator's precedence was read statically and Ryuzi's is checked in `tests/sessions.rs` and `tests/terminal_sessions.rs`. The comparator's aliases, entitlement and retirement checks remain outside this change.
- 2026-12-14, Print can continue or resume with verbose stream-json output, including with user-record input (`fixtures/print/stream-json-input.json` and `tests/stream_json.rs`). With record input and empty stdin, a missing resume target or an occupied explicit Session ID exits 0 without a message. With a valid record and a missing resume target, Ryuzi writes the refusal to stderr. The comparator also emits a result record by static reading. Concurrent reclaim of a dead writer's lock is suspected to admit two writers.

- 2026-12-14, Print checks explicit Session IDs before reading stdin and checks them again when it opens a journal after input. A missing `--resume` ID exits 1, writes the stderr diagnostic and emits one startup failure result with stream-json output. A taken `--session-id` exits 1 with a stderr diagnostic and empty stdout. A valid resume with empty record input still exits silently (`fixtures/print/session-open-refusals.json`, evidence `6555a18b-b931-4130-9778-1b6b9168586d`). Ryuzi's exclusive-writer refusal under ADR 0010 still applies when the picker selects a Session with a live writer (`fixtures/sessions/resume-picker-and-continue-120x40.json` and `tests/terminal_sessions.rs`). Two starts can still race to reclaim a dead writer's lock.

- 2026-12-15, After a failed shell Turn, live history and replay agree on the retained conversation and any successfully journaled error. A request that was sent and failed keeps its prompt and any completed tool exchanges live, and the journal closes it with a checksummed `turn-error` record (diagnostic, status and error type) rather than a synthetic reply; a reopened Session shows the error row and sends the same conversation. A Turn that sent nothing is still dropped, and older journals open as before. Withdrawal also moves the writer back, so the next prompt is a sibling of the withdrawn prompt and an immediate exit still reopens the withdrawn prompt (evidence `98023d9e-3f9f-44cb-898b-5dc65bd12c36`, `3e55ac14-1bdd-4909-b504-20d3392ad730`). The recorded differences between live and replay stay open. Recorded open: an error class can stand in for actual wire delivery; a failed `turn-error` append can lose the diagnostic and fall back to the old synthetic repair; streamed text shown before a drop is absent on replay; plain replies can differ between live and replay; and a journaled command between withdrawal and the next prompt can select the journal branch first.
