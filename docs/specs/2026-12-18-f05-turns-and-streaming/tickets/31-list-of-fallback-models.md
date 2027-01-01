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

- [ ] AC1 The reference's behaviour is recorded by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in text, json and stream-json and in the shell at 120x40, for a list of two Models: the main Model overloaded three times and the first fallback too; the main Model answered with 404 `not_found_error`, with 403 `permission_error` and with a 400 that is not sent again; every Model of the list refused; a list that holds the main Model, a Model twice, an empty element and `default`; the `fallbackModel` setting alone and beside the option; and a second Turn after the switch. Verify: manual: the new fixture tests/fixtures/print/fallback-model-list.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given a list, when a Model of it is overloaded as 16 counts it, then the next request goes to the next Model of the list, each Model is asked as often as recorded, and the next Turn starts at the main Model again. Verify: a test at the executable seam compares the Model of every request.
- [ ] AC3 Given a Model that is not found, denied or blocked, or an error that is not retried, then the Turn goes on with the next Model of the list as recorded, before any content only (ADR 0009). Without a fallback Model the Turn ends as today, and the one request without streaming after a 404 stays. Verify: a test at the executable seam for each answer, with and without a list.
- [ ] AC4 Given `fallbackModel` in the settings, then it applies as the option does, the option wins over it, and in an untrusted Workspace a project or local file's value is withheld with the notice of ADR 0006. `default` in the list names the Model that the user's settings make the default, and is passed over when there is none (ADR 0020). Verify: a print-mode test for each source.
- [ ] AC5 Given a list with a Model of another Provider, a Combo or the public free lane as the main Model, then the run is refused before any request as today. Verify: the existing tests of these refusals stay green. The half of `print_fallback_refuses_a_different_recipient_or_an_unsupported_list_before_dispatch` that refuses a list changes its expectation.
- [ ] AC6 Given the switch, then text output says nothing, `modelUsage` names each Model that answered, stream-json has the recorded record (f01/R34), and the shell draws the recorded row with the reason and the Models' IDs. Verify: the tests of AC2 and AC3 compare the formats, and a test at the interactive seam compares the rows.
- [ ] AC7 The ledger row of R36 in `ledger.md` names the new tests as proof, and its only gap is the fallback variables (23). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed at AS2 of the root spec, on conhost (ADR 0001), at 120x40. The system prompt and the tool descriptions are Ryuzi's own wording (ADR 0025) and are not compared by characters. A run that the recording gives no `--model` gets `--model claude-opus-5-5` (ADR 0020).

## Edge cases to pin

- Spaces around a comma do not belong to an ID.
- An ID that holds a comma can be named in the setting's array only.

## Scope

Owns: turn/fallback-model.
Touches shared: `crates/ryuzi-engine/src/domain/retry.rs` (the switch), the option parser, and the settings reader (one key).
Out of scope: the fallback variables and a refused reply (23), the step down to an older version of a Model when a whole list is unavailable (f04-provider-access-and-models/19), and Models of another Provider in a list, which need the consent of ADR 0075.

## Hints (may be stale)

The `print_fallback_*` tests are in `apps/cli/tests/print.rs`, and the shell's are `shell_fallback_*` in `apps/cli/tests/terminal_launch_options.rs`.

## Open questions

None.
