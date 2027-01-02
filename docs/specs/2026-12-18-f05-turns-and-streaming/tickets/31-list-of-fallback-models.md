---
id: f05-turns-and-streaming/31
type: story
title: "A list of fallback Models, also for a Model that is not available"
status: ready-for-agent
blocked_by: [16]
covers: [R36]
areas: [turn/fallback-model]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 31: A list of fallback Models, also for a Model that is not available

## Outcome

`--fallback-model sonnet-id,haiku-id` and the `fallbackModel` setting name several Models that a Turn tries in order, when a Model is overloaded, not found, denied or blocked, or fails for good. Demo path: run `ryuzi -p --model missing --fallback-model backup` against a mock Provider that answers 404 for `missing`, and get the reply of `backup`.

## Why

Two halves of R36 were in no ticket. Spec: f05-turns-and-streaming R36.

- The option takes a list: "Models to fall back to when the main model is busy or unavailable (comma-separated, in order)" (`chunk-ht86dyvc.js`). Ryuzi refuses a list with exit status 1, and `print_fallback_refuses_a_different_recipient_or_an_unsupported_list_before_dispatch` pins that. ADR 0034 left the list open. `fallbackModel` is an array, `default` in it means the default Model, and the option wins over it (`chunk-w5hzhzjk.js`). Ryuzi accepts the key without effect.
- The reference also moves on when the Model is not found, denied or blocked (`Switched to <X> because <Y> is not available`) and, as a last resort, after an error that is not retried (`… returned an error that could not be retried`) (`chunk-7pst6nva.js`, `Tv`). Ryuzi moves on after three overloads only.

ADR 0034 (as amended 2027-01-01) takes both over. The consent of ADR 0010 and the destination rules stay.

## Interfaces

Consumes (exists at this ticket's base):
- `the consecutive-overload rule` (from 16)
- The switch to one fallback Model in print mode and in the shell, with its request built for that Model (existing, ADR 0034).
Produces (exact, because 23 builds on it):
- `the ordered list of fallback Models and the reasons that move a Turn on in it`

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/print/fallback-model-list.json holds each answer that moves a Turn on and each that does not, every Model refused, the forms of the list, the `fallbackModel` setting alone and beside the option, and the next Turn, in text, json and stream-json and in the shell at 120x40, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given a list, when a Model of it is overloaded as 16 counts it, then the next request goes to the next Model of the list, each Model is asked as often as recorded, and the next Turn starts at the main Model again. Verify: a test at the executable seam compares the Model of every request.
- [ ] AC3 Given a 404, a 403 that names the Model as the edge cases say, a 400 or a 422 that is not sent again, or the first 500, then the Turn goes on with the next Model of the list as recorded, before any content only (ADR 0009). Given a 401, a 413, a 429 or any other 403, then no fallback Model is asked (cases `401-stream`, `413-stream`, `429-stream`, `429-retry-stream` and `403`). Without a fallback Model the Turn ends as today, and the one request without streaming after a 404 stays. Verify: a test at the executable seam for each answer, with and without a list.
- [ ] AC4 Given `fallbackModel` in the settings, then it applies as the option does, the option wins over it, and in an untrusted Workspace a project or local file's value is withheld with the notice of ADR 0006. `default` in the list names the Model that the user's settings make the default, and is passed over when there is none (ADR 0020). Verify: a print-mode test for each source.
- [ ] AC5 Given a list with a Model of another Provider, a Combo or the public free lane as the main Model, then the run is refused before any request as today. Verify: the existing tests of these refusals stay green. The half of `print_fallback_refuses_a_different_recipient_or_an_unsupported_list_before_dispatch` that refuses a list changes its expectation.
- [ ] AC6 Given the switch, then text output says nothing, `modelUsage` names each Model that answered, stream-json has the recorded record (f01/R34), and the shell draws the recorded row with the reason and the Models' IDs. Verify: the tests of AC2 and AC3 compare the formats, and a test at the interactive seam compares the rows.
- [ ] AC7 The ledger row of R36 in `ledger.md` names the new tests as proof, and its only gap is the fallback variables (23). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed at AS2 of the root spec, on conhost (ADR 0001), at 120x40. The system prompt and the tool descriptions are Ryuzi's own wording (ADR 0025) and are not compared by characters. A run that the recording gives no `--model` gets `--model claude-opus-5-5` (ADR 0020).

## Edge cases to pin

- Spaces around a comma do not belong to an ID.
- An ID that holds a comma can be named in the setting's array only.
- The list ends after three different Models, and the main Model takes one of the three places when the list names it. It is not asked a second time (cases `list-of-four`, `list-of-four-with-main-first` and `list-main-second`).
- A list that leaves no other Model, as the main Model alone, `,` or an empty text, is no error: the run has no fallback Model. An empty option also takes the setting away (cases `list-main-only`, `list-empty` and `setting-and-empty-option`).
- A `fallbackModel` that is a string, or that holds an element that is no string, has no effect and brings no message. The list of a local file replaces the user's and does not join it (cases `setting-string`, `setting-number-element` and `setting-user-and-local`).
- A 403 moves the Turn on when its message holds `model:` (reason `permission_denied`) or the ID of the Model that was asked (reason `last_resort`), and not otherwise (the cases that begin with `403`).
- With a fallback Model named, the first 500 moves the Turn on without a retry (reason `server_error`). Without one it is retried (cases `500-stream` and `none-500-stream`).
- A 404 whose message does not hold `model:` is asked once more without streaming before the switch, and the notice quotes the answer. A 404 with it is asked once more on the last Model only (cases `404-plain-stream` and `all-404`).
- The last Model has no switch after it, so its overloads follow 16 (cases `all-529` and `overloaded-last-is-opus`).
- An overload that comes as an error event before any content counts as a 529. After content there is no switch (the cases that begin with `stream-`).
- The next request of the same Turn stays with the Model that answered (case `turn-goes-on-after-tool`).
- In the recording `default` is the build's own default Model, also where the user's settings name another. Ryuzi has no such Model, so AC4 follows ADR 0020 (case `list-default-with-model-setting`).
- Auto mode passes over a Model of the list in which it does not run (cases `shell-overloaded-two` and `print-auto-mode-two`).
- The notice ends with `· context window 1M → 200K tokens` when the next Model's window is smaller (case `404`).

## Scope

Owns: turn/fallback-model.
Touches shared: `crates/ryuzi-engine/src/domain/retry.rs` (the switch), the option parser, and the settings reader (one key).
Out of scope: the fallback variables and a refused reply (23), the step down to an older version of a Model when a whole list is unavailable (f04-provider-access-and-models/19), and Models of another Provider in a list, which need the consent of ADR 0075.

## Hints (may be stale)

The `print_fallback_*` tests are in `apps/cli/tests/print.rs`, and the shell's are `shell_fallback_*` in `apps/cli/tests/terminal_launch_options.rs`.

## Open questions

None.
