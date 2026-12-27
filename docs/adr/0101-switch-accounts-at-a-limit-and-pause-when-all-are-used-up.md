# 0101. Switch to another saved account at a limit, and pause when all are used up

- Status: accepted
- Date: 2026-12-27
- Decided by: the owner for the switch in `/connect`, the message and the pause; the rest is the agent's call
- Kind: deliberate difference
- Deviates from reference: yes: the reference has one account at a time, so it neither goes on with another one nor waits for the first of several to reset
- Spec: f04-provider-access-and-models/R68; f04-provider-access-and-models/R46
- Amends: 0009
- Amended by: none
- Superseded by: none

## Context

On 2026-12-26 nine background agents ended at once at the five-hour limit of one Claude subscription, although two more accounts of the same Provider were connected. The error named neither the limit nor its reset, and nothing went on after the reset.

A Combo passes over an account at its limit ([ADR 0062](0062-pass-over-a-refused-account-and-remember-a-confirmed-limit-in-a-combo.md)), but it is a route of its own with a strategy, chosen before the Session starts. Its sub-agents never move, and when every target is used up it fails. The owner asked for a switch in `/connect` that a person turns on once for the accounts already there.

## Decision

**The switch.** The accounts of a Provider in `/connect` have one more row, "When an account reaches its limit", Off or On, Off at first. It is saved in the user's `settings.json`, per Provider:

```json
{ "switchAccountAtLimit": { "anthropic": true } }
```

Only `true` turns it on, and Off takes the Provider out again. It is a standing consent: the conversation, and the sub-agents' own, may go to the other saved accounts of this Provider. So it is read from the user's file alone, never from a project's, a local or a flag's settings, and it is read again when it matters, so that turning it off holds at once for every request that has not gone out. An API key is a saved account too, and the row says that it is billed by use when one is saved.

**What counts as the account's limit.** The proofs a Combo already takes, now carried by the answer itself (`Answer::reached`), and nothing else:

- a Claude subscription's 429 with one of its two limit headers (ADR 0062);
- a ChatGPT subscription's 429 for a reached usage or spend limit or an exhausted quota (ADR 0062). Usage that the plan does not include is no limit: no reset gives it back;
- OpenCode Go's `GoUsageLimitError` ([ADR 0084](0084-add-opencode-go-and-fall-back-in-live-terminal-tests.md));
- any other subscription's 429 while the levels last read for that account say that a limit is reached. This is all that Antigravity gives.

An API key's 429, another 429 and a 5xx keep the retries of [ADR 0009](0009-retry-only-before-response-content.md) and end as before.

**Moving on.** With the switch on, a request refused at such a limit before any content goes out again, with the same Model and effort, on the next saved account of the same Provider: in the list's order, starting after the one refused, passing over each account whose limit is known. Known are the levels that the replies carry and the limits a Combo remembers (`combo-limits.json`), which this writes too, by the Combo's own function. There is no second store. A weekly limit of one Model family is remembered for the Model alone.

An account just moved to that refuses its sign-in, or does not have the Model, is passed over for the rest of the run, with a line that names it. Without that one old sign-in would end everything the switch is for.

It holds for every request of a Session that no Combo routes: the conversation, its compaction, direct, nested and background sub-agents, teammates, a workflow's agents, observers and the short helpers. A request never goes to another Provider. A sub-agent that a yes let go to another Provider (ADR 0100) moves among that Provider's accounts, by that Provider's own switch and only while the yes stands. Reasoning still goes only to its origin: each account is sent the conversation as it was, without the others' reasoning blocks.

**The Session's account.** The Session stays on the account it moved to, as if the person had chosen it there for this Session only. The saved default does not change, and nothing moves back after a reset.

**What already runs.** A request asks for its account when it goes out. One whose account the Session has left at its limit goes to the account the Session uses now, so a running background agent takes up the new one with its next request, and keeps its Model, its effort and its conversation. An account the person chose in `/connect` meanwhile does not pull along what still works on another one. A sub-agent's metadata names a Model and an effort and never an account, so nothing in it changes.

**One move, one line.** The choice is made in one place, under one lock. The first request refused on an account moves the Session. Each later one that was refused there finds the account already left and follows without a word. The line names both accounts by their labels, the limit when the reply named it, and the reset in local time, with the date when it is not today:

`alfin3 reached its weekly limit, which resets 30 Dec 02:00. Going on with alfin2.`

The shell adds it to the transcript, and it is kept nowhere else, as a Combo's lines are.

**The pause.** When no saved account of the Provider is left, the request waits instead of failing, and so does each other one that comes to it, without asking an account that is known to refuse. A short request whose reply nothing needs, such as a title's or a progress line's, ends instead. The shell shows it where a running Turn shows its state:

`All Anthropic accounts are used up. Going on at 13:30 (in 2 h 10 min) · Esc to stop`

It takes one row where it fits and two where it does not. When only background agents wait, the same row stands there without a Turn and names them instead of Esc. The wait

- ends at the earliest known reset, five seconds later, for the Provider's clock and this one's are not the same;
- counts by the wall clock and looks once a second, so a machine that slept goes on as soon as it wakes;
- ends early when an account becomes usable: one signed in or chosen in `/connect`, also by another Ryuzi process, or one passed over for its levels alone that are read as free again. An account the person chooses is tried at once, whatever is remembered about it. `/connect` opens at once while the running Turn waits, where it is queued behind a Turn that works;
- ends with the interrupt of its own request: Esc for the Turn, a stop for an agent or a workflow, all of them when the shell is left;
- ends with the request's error when the switch is turned off or no account is left.

A sub-agent's watchdog against a silent request does not count the pause as silence.

**A reset that is missing or proves wrong.** The account is tried again after one minute, then two, four and so on, up to thirty, for each refusal in a row, or at the reset the reply names when that is later. Refusals of requests that went out before the last one was noted count as one. A reply resets the count.

**Without a person** (print mode, stream-json) the move works where the user's settings turn it on, and its line goes to stderr. Nothing waits: when all accounts are used up the run ends with the error. A Session that a background worker hosts is a shell's, which a person can open, and waits.

**The error's own words.** An error at an account's limit names the limit and its reset when the reply gave them, with the switch and without: `API Error: Request rejected (429) · <the Provider's message> The account's weekly limit is reached. It resets 30 Dec 02:00.` A Provider's message that tells the time already is not told it twice.

This amends ADR 0009, whose retries stay with one destination: under the switch a request may go out again to another account, which is no retry and takes none of the retries' count.

## Options not chosen

- **A Combo made of the accounts behind the scenes.** It would change `/model`, the effort rules and the title of a plain Session, and a Combo neither moves sub-agents nor waits.
- **A setting for all Providers at once.** The consent is about who receives the conversation, and that is a Provider's accounts.
- **Going back to the first account after its reset.** Each change of account drops the other one's reasoning and its prompt cache.
- **Pulling every running agent along when the person chooses another account.** It would drop the reasoning of agents that work, for nothing.
- **A wait in print mode.** Nobody is there to stop it, and a script expects an end.

## Consequences

- A Session taken up again starts on the saved default, as after a choice for one Session. When that is another account than the one that received it last, the shell asks and print mode refuses, as before.
- The reference's `autoContinueAtUsageLimit` (f04/R54) stays unmeasured. When it is built it takes the same wait.
- A weekly limit of every account can mean a pause of days. The row says until when, and the person decides.
- An account's remembered limit is trusted until its reset, as in a Combo (ADR 0062). A reset credit that lifts it earlier is taken up by choosing the account in `/connect`.

## Evidence

- No recording: the reference has no second account.
- The proofs are named in the ledger row of f04-provider-access-and-models/R68.
