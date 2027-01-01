---
id: f04-provider-access-and-models/48
type: story
title: "A conversation of another account asks first, and a script can answer"
status: ready-for-agent
blocked_by: []
covers: [R70]
areas: [access/account-question]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 48: A conversation of another account asks first, and a script can answer

## Outcome

A conversation that another account or key of the same Provider started does not go on without a word. The shell offers to leave, to sign in again, to go on in a copy, or to go on and not ask again. A script says it with `--allow-account-switch` or `--fork-session`. Demo path: run `ryuzi -p` with the account `work`, then `ryuzi -p -c --account personal --allow-account-switch`, and get a reply.

## Why

From 2.1.339 on the reference asks before a conversation continues on a different account or organization than it started on, with a choice that ends the question for good and the variable `CLAUDE_CODE_DISABLE_ACCOUNT_DIALOG` (changelog 2.1.339). Since 2.1.341 and 2.1.348 `claude -p` stops in that case, and `--allow-account-switch`, `--fork-session` or the variable lets it go on. Background Sessions ask too (changelog 2.1.347). The entries of 2.1.341 and 2.1.347 say "rolling out", so a run without a sign-in may not show the question. Spec: f04-provider-access-and-models R70.

Ryuzi already stops. The shell asks through its history question, and print mode refuses with exit status 1 (`apps/cli/tests/sessions.rs::print_history_stays_with_the_saved_account_revision`), also with `--fork-session`. What is missing is every answer but "no": a script has none, and the shell's question names a Provider where the account is what differs.

ADR 0101 stays as it is: the switch "When an account reaches its limit" is a standing yes for the saved subscriptions of one Provider, and no request moves from a subscription to an API key by itself. ADR 0010 and ADR 0101 (as amended 2027-01-01) name the new answers. Another Provider is never covered by them: its consent is ADR 0075's.

## Interfaces

Consumes (exists at this ticket's base):
- The account and the revision that each Session's journal keeps, and the check before every dispatch (existing).
- The history question of the shell and the refusal of print mode (existing, R50).
- `--fork-session` with `--resume` and `-c` (existing, F06).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` with two API keys that are not real: a Session started with the first and resumed with the second, in print mode (no option, `--allow-account-switch`, `--fork-session`, and `CLAUDE_CODE_DISABLE_ACCOUNT_DIALOG=1`), and in the shell at 120x40 with each choice. The fixture holds stdout, stderr, the exit status, the rows, the requests and the files that remember the answer. Verify: manual: the new fixture tests/fixtures/access/account-question-120x40.json exists, names the reference build, and `make docs-check` accepts it. Where the reference does not ask for two keys, the fixture says so, the strings of 2.1.358 give the texts, and AC2 to AC7 hold as they are written here.
- [ ] AC2 Given a Session of the account `work` and a run with `personal`, when print mode resumes or continues it with no option, then no request is sent, the exit status is 1, the journal is unchanged, and stderr says that the conversation belongs to another account and names `--allow-account-switch` and `--fork-session`. Verify: a test at the executable seam, in place of the present line in that case.
- [ ] AC3 Given `--allow-account-switch` or `RYUZI_DISABLE_ACCOUNT_DIALOG=1` (ADR 0004), then the run goes on in the same Session with the other account. Given `--fork-session`, then it goes on in a copy with a new ID and the original is unchanged. Verify: a test at the executable seam reads the requests and both journals, for a saved key, a saved subscription and the key of the environment.
- [ ] AC4 Given the shell reopens such a Session, when the first prompt is submitted, then a question comes before any request, with the choices of the recording: leave, change the sign-in (which opens `/connect` on that Provider), continue in a copy, continue, and continue and do not ask again. Each does what it says, and Esc sends nothing. Verify: a test at the terminal seam for each choice compares the rows and the requests.
- [ ] AC5 Given "do not ask again", then the answer is kept in the user's own settings file and holds as far as the recording shows, for this pair of accounts or for all. The question comes back when the member is taken out, and a project file, a local file or an extension cannot set it. Verify: a test reads the file and starts a second Session, and one with the member in a project file is asked.
- [ ] AC6 Given the other recipient is another Provider, or the same Provider at another base URL, then none of the options lets the history go, and the refusals of ADR 0010 stay as they are. Verify: the existing tests of R50 stay green, and a test adds `--allow-account-switch` to both cases.
- [ ] AC7 Given a background Session that is woken on another account, then it sends nothing and shows that it waits for an answer, and the next message in it brings the question. Verify: a test at the terminal seam with two synthetic accounts.
- [ ] AC8 The ledger row of R70 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. The question is observed at AS2, 120x40, and the destination of each request at AS3 with one loopback Provider for each account.

## Edge cases to pin

- An account that was signed in anew (`--replace`) has a new revision and counts as another one, as the same test pins. The new options let it go on too.
- A renamed account is the same account, as the same test pins.
- The switch of ADR 0101 is on: between the saved subscriptions of that Provider nothing is asked.

## Scope

Owns: access/account-question.
Touches shared: the option parser (one option), the history question's panel, and `apps/cli/tests/sessions.rs` (the case `--fork-session` of the existing test changes its expectation).
Out of scope: history for another Provider (R50, delivered), moving accounts at a limit (R68, delivered), and an account that a host hands down (R19).

## Hints (may be stale)

The strings of 2.1.358 hold `This session belongs to another account. Send a message to see your options.`, `Continuing this conversation in a new account shares its history, including the files that Claude read, with that account.`, `To continue on the current sign-in, add --allow-account-switch (same session)` and `To continue in a copy on the current sign-in, add --fork-session.` Ryuzi's refusal is in `apps/cli/src/adapters/input/print.rs`, and the question's rows are in `apps/cli/src/adapters/input/tui/conversation/panels.rs`.

## Open questions

None.
