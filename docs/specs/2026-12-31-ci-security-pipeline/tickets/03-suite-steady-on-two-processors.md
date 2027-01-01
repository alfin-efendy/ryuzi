---
id: ci-security-pipeline/03
type: bug
title: "Tests that need a fast computer fail on two processors"
status: done
blocked_by: []
covers: [R19]
areas: [suite-timing]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: "https://github.com/alfin-efendy/ryuzi/pull/230"
---

# 03: Tests that need a fast computer fail on two processors

## Outcome

The full default lane passes on Linux with 2 processors and 8 GB of memory, which is what GitHub gives a private repository.

## Why

A test that fails now and then turns "CI Gate" red for changes that did nothing wrong, and nothing retries it. Spec: ci-security-pipeline R19, R6, D2, Behaviour, edge cases and errors.

## Current behaviour

In one run of the full default lane on `2de60b544`, in an Ubuntu 26.04 container with 2 processors and 8 GB of memory, 7,491 tests passed and these two failed:

- `adapters::input::tui::tests::leaving::a_queued_prompt_goes_along` in `ryuzi`, with "not left", while the screen already shows the answer that comes after leaving.
- `application::driver::tests::launcher::a_run_that_a_message_started_outlives_its_sender` in `ryuzi-engine`. It expects that "beta" finished, and gets `Agent "alpha" failed: no reply for Say A.`

In a second run, on another pair of processors, this one failed:

- `adapters::input::tui::tests::subagent_recordings::messages::a_sub_agents_message_joins_the_running_turn_after_its_tool_round` in `ryuzi`.

All three pass on computers with 10 or more processors. More tests may do the same, because few runs were made. To reproduce, run `tools/test/test.sh --no-fail-fast` in such a container.

## Interfaces

Consumes: nothing from this set.
Produces (exact, because 13 builds on it):
- The full default lane of the root passes on Linux with 2 processors and 8 GB of memory, run after run

## Acceptance criteria

- [ ] AC1 For each test named under Current behaviour, the pull request names the cause at its place in the code, with a run that shows it. Verify: a run in which the cause is forced, such as a delay at that place, fails without the fix and passes with it.
- [ ] AC2 The full default lane passes three times in a row in a container with 2 processors and 8 GB of memory. Verify: `tools/test/test.sh --no-fail-fast` in an Ubuntu 26.04 container with those limits, as a user without root rights, and the summary of each run.
- [ ] AC3 Each repaired test still fails when the behaviour it checks is broken. Verify: the behaviour broken on purpose, once for each test.
- [ ] AC4 No repair is a retry, a skipped test, a sleep or a longer limit. Verify: a review of the change.

## Test seam

The tests themselves, run under a limit of 2 processors.

## Edge cases to pin

- A further test that fails in the runs of AC2 belongs to this ticket too.
- A failure whose cause lies in Ryuzi and not in the test is repaired in Ryuzi, with the test as its regression test.

## Scope

Owns: suite-timing.
Touches shared: test modules in `apps/cli` and `crates/ryuzi-engine`, which 01 also changes at other places.
Out of scope: tests that fail on Windows or macOS runners (15), and making the suite faster.

## Hints (may be stale)

No cause is proven yet. The helper `asked_for` of the first test waits for the row "Moving to the background…", which is on the screen only for a moment. A test thread that gets no processor in that moment misses it. More than 20 places use that helper. In the second test the stand-in for the Provider has a time limit of its own, and seems to give up before the test hands it the reply.

## Open questions

None.
