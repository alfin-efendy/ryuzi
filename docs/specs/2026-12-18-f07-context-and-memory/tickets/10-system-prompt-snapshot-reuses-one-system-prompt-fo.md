---
id: f07-context-and-memory/10
type: story
title: "--system-prompt-snapshot reuses one system prompt for a conversation"
status: ready-for-agent
blocked_by: [09]
covers: [R17]
areas: [context/prompt-snapshot]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: --system-prompt-snapshot reuses one system prompt for a conversation

## Outcome

A Session records its system prompt on its first request. Every later request and every resume sends that record unchanged, also when the resuming launch passes other prompt text. `--system-prompt-snapshot off` renders the prompt fresh on every request, and the sub-agent switch `RYUZI_SUBAGENT_PROMPT_SNAPSHOT` makes sub-agents record theirs. Without the option the default is `on`. Demo path: run `-p` with `--append-system-prompt ONE`, resume that Session with `--append-system-prompt TWO`, and read the third block of the resumed request's system field: it holds `ONE`.

## Why

Nothing records the option, and Ryuzi shows it in help only and keeps no snapshot. The comparator's help text names the choices `on` and `off`, the default `on`, and the end of a record: "until the conversation is compacted". Spec: f07-context-and-memory R17.

## Interfaces

Consumes (exists at this ticket's base):
- The three-block system field and its option joins (existing; ADR 0044).
- The hidden-option table and the help row of `--system-prompt-snapshot <on|off>` (existing).
- The sub-agent runner of the `Agent` tool (existing).
Produces (exact, because no other ticket builds on it):
- Nothing.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build 2.1.358 run offline, when the cases below run through print `launches` that share one profile and one working folder, then the observations are recorded in the new fixture tests/fixtures/context/system-prompt-snapshot-print.json. The cases are (a) no option, a first run with `--append-system-prompt ONE` and a resume with `--append-system-prompt TWO`; (b) the same with `--system-prompt-snapshot on`; (c) the same with `--system-prompt-snapshot off`; (d) a value other than `on` and `off`; (e) the variable `CLAUDE_CODE_SUBAGENT_PROMPT_SNAPSHOT=1`, with a sub-agent started in the first run and another after the resume, once in the mode of (a) and once in the mode of (c); (f) an interactive case with two launches, where `/compact` runs in the first and the second continues the Session with `--append-system-prompt TWO`. Verify: the file exists with the members of `tests/fixtures/context/file-mentions-more-print.json`, each case names its argv and environment, and `make docs-check` exits 0.
- [ ] AC2 Given cases (a) to (c), when Ryuzi runs the same launches with `RYUZI_` names where the recording used `CLAUDE_CODE_` names (ADR 0004), then the resumed request's system field has the blocks and cache markers of ADR 0044, and its third block holds the first run's text where the recording shows reuse and the second run's text where it shows a fresh render. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given case (d), when Ryuzi gets that value, then stderr and the exit status equal the recording and no request is sent. Verify: the same test.
- [ ] AC4 Given case (e), when `RYUZI_SUBAGENT_PROMPT_SNAPSHOT` is set to the recorded value, then each sub-agent's system field is equal to the earlier sub-agent's where the recording shows reuse, and is rendered fresh where it does not. Verify: the same test.
- [ ] AC5 Given case (f), when Ryuzi runs the same two launches, then the first request after the compaction carries the text that the recording shows. Verify: a test at the shell seam (AS2) compares the fixture.
- [ ] AC6 The ledger row of R17 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records. The system field is compared block by block: the count of blocks, the cache markers and the user's own option text verbatim. Ryuzi's own prose in the blocks is compared by equality between Ryuzi's first and resumed requests, because that prose is Ryuzi's own (ADR 0025). AC5 runs at AS2 on conhost at 120x40 (ADR 0001). The recording is made through the harness's print cases with `launches` (a `{sid}` placeholder carries the Session id into the resume) and its interactive cases, with the loopback mock Provider, a dummy key and no sign-in. The existing tests of the area stay as guards.

## Edge cases to pin

- A resume of a Session that has no record renders fresh and records on that request.

## Scope

Owns: context/prompt-snapshot.
Touches shared: none.
Out of scope: where a Session is stored (F06). The default of `off` under `--bare`: `--bare` does not exist at this ticket's base.

## Hints (may be stale)

Risk medium: the snapshot is kept with the Session, which F06 owns. Its record is a Ryuzi journal record kind, as ADR 0048 decides for the environment records. A test that resumes with changed prompt text and expects a fresh render needs `--system-prompt-snapshot off`.

## Open questions

None.
