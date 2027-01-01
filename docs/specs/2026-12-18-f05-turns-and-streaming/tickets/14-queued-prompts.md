---
id: f05-turns-and-streaming/14
type: story
title: "Queued prompts match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R17, R20]
areas: [turn/queued-prompts]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: Queued prompts match their fixtures

## Outcome

A prompt submitted while a Turn runs or waits to retry is queued, joined, moved back with Up and sent at once, as the fixtures record. What waits does not start the work again that the user stopped with Esc. Demo path: run the new terminal tests and see each recorded frame pass.

## Why

Two fixtures are compared by no test, `queued-input-during-529-wait-120x40.json` and `queued-retry-keys-120x40.json`. `apps/cli/tests/terminal_waiting.rs` replays the four variants of `queued-prompt-120x40.json` (`queued_prompt_esc`, `queued_prompt_up`, `queued_prompt_send_now`, `queued_prompt_turn_fails`).

One of those four is probably a fault and not the product. The vendor fixed in 2.1.353 that a queued message, a background task's report or an active `/goal` restarted work the user had stopped, with telemetry off (changelog 2.1.353), and every recording was made with telemetry off. In the variant with Esc the queued prompt runs at once, and Ryuzi does the same today. So Esc with work that waits is recorded again on 2.1.358. A second fix concerns what is typed during `/compact` or a `!` command: it goes out as one message and not as one Turn for each (changelog 2.1.348). Ryuzi joins waiting prompts (`submit_waiting`), and no test holds it for those two. Spec: f05-turns-and-streaming R17, R20.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the four variants of `tests/fixtures/terminal/queued-prompt-120x40.json`, when `Queued text` is queued under the running prompt `First prompt.`, then (a) Esc commits `● Alpha` and the interruption row, and AC3 decides what becomes of the queued prompt; (b) Up moves the queued text into the composer as a draft, removes the queued row, sends nothing, the Turn goes on to its end, and Enter later sends the draft as a new Turn after the assistant text `Alpha\nBravo\nCharlie.`; (c) `ctrl+x ctrl+s` ends the Turn with no interruption row and sends the queued prompt at once, after the assistant text `Alpha\n` and with no interruption marker; (d) when the Turn of `Say hello.` fails (a 500 with `x-should-retry: false`, after the retries the recording shows), the queued prompt runs at once and its user message holds `Say hello.\n` and `Queued text`. Verify: the tests `queued_prompt_up`, `queued_prompt_send_now` and `queued_prompt_turn_fails` stay green, and `queued_prompt_esc` follows AC3.
- [ ] AC2 Given the three variants of `tests/fixtures/terminal/queued-input-during-529-wait-120x40.json` (a 529 with `retry-after: 20`), when prompts are sent during the retry wait, then each is queued under the waiting prompt with `⎿  Queued · ctrl+x ctrl+s to send now` under the latest queued prompt only and the placeholder `Press up to edit queued messages`, the first prompt alone is retried when the wait ends, and the queued prompts then go together as one user message with one text block per prompt and an LF added to every block but the last (`Say two.\n`, `Say three.`). A slash command sent during the wait runs at once and is not queued. `ctrl+x ctrl+s` ends the wait at once and sends the waiting prompt and the queued prompt in one user message (`Say hello.\n`, `Say two.`), with no separate retry and no interruption row. Given the two variants of `tests/fixtures/terminal/queued-retry-keys-120x40.json` (a 529 with `retry-after: 10`), when Up is pressed, then the queued text is in the composer and the second request retries `QUEUE_ACTIVE` alone, byte-identical to the first. When Esc is pressed instead, then the wait is interrupted, and where AC3's recording differs from the second request of this fixture, AC3 decides. Verify: a test at the interactive seam compares the five variants.
- [ ] AC3 The reference's Esc with work that waits is recorded on 2.1.358 by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, at 120x40: Esc under a streaming Turn and Esc in a retry wait, each with `Queued text` queued; Esc under a streaming Turn while a background sub-agent still works and reports 20 seconds later; and two prompts typed during a running `/compact` and during a running `!` command. Each case holds the rows, the composer, and every request of the two minutes after the key. Verify: manual: the new fixture tests/fixtures/terminal/esc-with-waiting-work-120x40.json exists, names the reference build, and `make docs-check` accepts it. The `!` case may have to run outside the sandbox.
- [ ] AC4 Given Esc with a queued prompt or a background report that comes later, then the queued prompt is kept, drawn or sent as recorded, and no request goes out that the recording does not have. Verify: a test at the interactive seam compares the three cases and waits out the recorded time on a test clock.
- [ ] AC5 Given two prompts typed during `/compact` or a `!` command, when it ends, then they go out as one user message with one text block each. Verify: a test at the interactive seam compares the request.
- [ ] AC6 The ledger row of R17 loses the gap about a queued prompt, and the ledger row of R20 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

Rows are compared as the fixture's `normalizations` say. Three differences are not compared here: the footer's mode label (the reference starts in auto mode and Ryuzi in `default`, ADR 0025), the spinner verb, tip row, banner and timings (F02), and the product name, which reads `Ryuzi` where the fixture reads `Claude` (ADR 0003).

Requests are compared by model, stream flag, message roles and order, and the functional text: the prompts, the partial reply and `[Request interrupted by user]`. The system prompt, the reminder and the environment text are Ryuzi's own wording (ADR 0025), so a test checks where they stand and not their characters. Title requests are F06's and are not compared.

## Edge cases to pin

- The retry wait of `queued-input-during-529-wait-120x40.json` lasts 20 s to 25 s by the rule `max(header × (1 + 0 to 25 %), backoff)`, so the test compares the wait by that range.

## Scope

Owns: turn/queued-prompts.
Touches shared: none.
Out of scope: the key bindings (F02), a goal after Esc (28), and the effort setting that the slash command of the second variant changes: the `output_config` field and the trailing system-role message of that variant's last request are F04's and are not compared here.

## Hints (may be stale)

The existing tests are `apps/cli/tests/terminal_waiting.rs::waiting_keys_s_send_now` and the waiting tests in `apps/cli/src/adapters/input/tui/tests.rs`.

## Open questions

None.
