# 0101. Switch to another saved account at a limit, and pause when all are used up

- Status: accepted
- Date: 2026-12-27
- Decided by: the owner for the switch in `/connect`, the message and the pause; the rest is the agent's call
- Kind: deliberate difference
- Deviates from reference: yes: the reference has one account at a time, so it neither goes on with another one nor waits for the first of several to reset
- Spec: f04-provider-access-and-models/R68; f04-provider-access-and-models/R46; f04-provider-access-and-models/R70
- Amends: 0009; 0089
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

Only `true` turns it on, and Off takes the Provider out again. It is a standing consent: the conversation, and the sub-agents' own, may go to the other saved accounts of this Provider. So it is read from the user's file alone, never from a project's, a local or a flag's settings, and it is read again when it matters, so that turning it off holds at once for every request that has not gone out. An account or a key that the person chose during a pause needs no such consent: what went on with it stays there when the switch is turned off. Settings that cannot be read or parsed are no answer: what this process last read holds, before any it is Off, and a file that is gone says Off. A person in the middle of an edit takes back no consent, and an edit of Ryuzi's own replaces the file whole. The same holds for the saved accounts: a `credentials.json` that another program holds for a moment says nothing of them, and the list last read stands.

It goes from subscription to subscription only. An API key is billed by use, so a saved one is passed over without a line, and the help of the row says so. A Session that the person put on a key stays there, also while its sub-agents move between the subscriptions, and the key's errors keep their way. A key that the person chooses in `/connect` during a pause, a saved one or the environment's, is for the conversation: the Turn or the summary that waits goes on with it, and so does all that the Turn waits for, a sub-agent in its foreground and those that one waits for in turn. An agent or a workflow at work in the background waits on for a subscription, for its short requests too, such as a page's that it reads: the interrupt of its run says whose they are. What the conversation starts or wakes after the choice runs on what the Session uses then, as without the switch: another agent or workflow, one that a message of it wakes, an observer's delivery. What an agent or a workflow at work in the background starts or wakes keeps to its starter's subscription instead, also after the reset: it moves and waits as its starter does. What an agent in the Turn's foreground starts goes with the Turn. A personal key of OpenCode Go belongs to a subscription and takes part.

**What counts as the account's limit.** The proofs a Combo already takes, now carried by the answer itself (`Answer::reached`), and nothing else:

- a Claude subscription's 429 with one of its two limit headers (ADR 0062);
- a ChatGPT subscription's 429 for a reached usage or spend limit or an exhausted quota (ADR 0062). Usage that the plan does not include is no limit: no reset gives it back;
- OpenCode Go's `GoUsageLimitError` ([ADR 0084](0084-add-opencode-go-and-fall-back-in-live-terminal-tests.md));
- any other subscription's 429 while levels read for that account after its last good reply say that a limit is reached. Antigravity's replies carry no levels, so they are read for such a 429, by the call that `/usage` makes and at most once a minute for an account, and the answer decides.

A limit that is only remembered proves nothing, for a reset credit or a larger plan lifts it early: it serves to choose the next account.

An API key's 429, another 429 and a 5xx keep the retries of [ADR 0009](0009-retry-only-before-response-content.md) and end as before.

**Moving on.** With the switch on, a request refused at such a limit before any content goes out again, with the same Model and effort, on the next saved account of the same Provider: in the list's order, starting after the one refused, passing over each account whose limit is known. Known are the levels that the replies carry and the limits a Combo remembers (`combo-limits.json`), which this writes too, by the Combo's own function. There is no second store. A weekly limit of one Model family keeps an account out for that family alone. What a Combo writes says so in a member `family`, which the Combo itself does not read: it passes the account over for every Model, as before. A good reply of an account takes back, for the switch in that process, what was kept of its limit before; the Combo's file stays as it is.

An account just moved to that refuses its sign-in, or does not have the Model, is passed over for the rest of the run, with a line that names it. Without that one old sign-in would end everything the switch is for. That it does not have the Model is what a 403 or a 404 says, and OpenCode Go's words for a Model that the account does not list; a request that is wrong itself, as with a tool's schema that the Provider cannot take, ends at once as without the switch. The sign-in is the account's; the Model, and whether the account is still on trial, are the account's and the Model's together, so that an agent that was answered on a small Model first takes nothing from the conversation.

Only a sign-in that its service refuses is final, or one that Ryuzi itself refuses before it sends anything, for it lacks a scope or the client that requests need, changed or is gone. A renewal, a list of Models, or the look-up of an Antigravity account's project, that fails for the network, a timeout, a 5xx or a 429, or because `credentials.json` cannot be read just then, leaves the account a candidate, which is tried again as after a missing reset, and so does a Provider that is not reached once a request went on from a limit: a machine that wakes has no network in its first second. Another account that is free takes over meanwhile, with the line `spare could not be reached for now. Going on with third.` A request that met no limit ends at a failed renewal with the words it always had. When the account that is due first is out for that alone, the pause says so and not that the accounts are used up: `Anthropic could not be reached. Trying again at 11:21 (in 1 min) · Esc to stop`. When a limit ends first, the row is the limit's.

**Extra usage.** An account whose plan is used up goes on answering when the person switched extra usage on at the Provider, and that is billed. Such an account counts as used up while another one is free: it takes nothing over, and a Session on it moves before its next request, with the line. When no account is free it goes on instead of a pause, for the person switched that on. Claude's and ChatGPT's replies tell this state, by a full window on a reply that succeeded. OpenCode Go's and Antigravity's do not, so there it goes unseen. A reply at exactly the full window may also have used the last of the plan, so the line ends with `, on extra usage` only when that is known: a Claude reply has a window above the full one, or says that its limiter refused while overage is allowed or that overage is in use, or the usage page last read says that extra usage is on (Claude) or that there are credits (ChatGPT). Without that the account counts as used up all the same, and the line has no such words.

It holds for every request of a Session that no Combo routes: the conversation, its compaction, direct, nested and background sub-agents, teammates, a workflow's agents, observers and the short helpers. A request never goes to another Provider. A sub-agent that a yes let go to another Provider (ADR 0100) moves among that Provider's accounts, by that Provider's own switch and only while the yes stands. Reasoning still goes only to its origin: each account is sent the conversation as it was, without the others' reasoning blocks.

**The Session's account.** The Session stays on the account it moved to, as if the person had chosen it there for this Session only. The saved default does not change, and nothing moves back after a reset.

**A refusal of one Model alone**, by its family's weekly limit or because the account does not have it, moves no Session, and neither does the limit of an account that the Session is not on, as when the person left it by hand while an agent works on there. It lends that Model another account: each later request to the Model goes there at once, and the Session and its other Models stay where they are, also when the Model is the conversation's own. The line is the same and is told once for each account that the Model leaves. The Model leaves the lent account at a limit as the Session leaves its own, the choice of another account in `/connect` counts for every Model, and an account that is no longer saved is lent no more. Two accounts that each serve what the other does not would else pull the whole Session to and fro, with one refused request and one line each time.

**What already runs.** A request asks for its account when it goes out. One whose account the Session has left at its limit goes to the account the Session uses now, so a running background agent takes up the new one with its next request, and keeps its Model, its effort and its conversation. An account the person chose in `/connect` meanwhile does not pull along what still works on another one. A sub-agent's metadata names a Model and an effort and never an account, so nothing in it changes.

**One move, one line.** The choice is made in one place, under one lock. The first request refused on an account moves the Session. Each later one that was refused there finds the account already left and follows without a word. The line names both accounts by their labels, the limit when the reply named it, and the reset in local time, with the date when it is not today:

`alfin3 reached its weekly limit, which resets 30 Dec 02:00. Going on with alfin2.`

The shell adds it to the transcript, and it is kept nowhere else, as a Combo's lines are.

**The pause.** When no saved account of the Provider is left, the request waits instead of failing, and so does each other one that comes to it, without asking an account that is known to refuse. A short request whose reply nothing needs, such as a title's or a progress line's in either of its forms, moves on too but ends instead of waiting. The shell shows it where a running Turn shows its state:

`All Anthropic accounts are used up. Going on at 13:30 (in 2 h 10 min) · Esc to stop`

It takes one row where it fits and two where it does not. When only background agents wait, the same row stands there without a Turn and names them instead of Esc. The wait

- ends at the earliest known reset, five seconds later, for the Provider's clock and this one's are not the same;
- counts by the wall clock and looks once a second, one look for all that wait, so a machine that slept goes on as soon as it wakes;
- ends early when an account becomes usable: one signed in or chosen in `/connect`, also by another Ryuzi process, or one passed over for its levels alone that are read as free again. An account the person chooses is tried at once, whatever is remembered about it. `/connect` opens at once while the running Turn, `/compact` or the summary before a prompt waits, where it is queued behind one that works. A sign-in begun there goes on beside what waits and never takes its place: it has its own Esc, its own error and its own end;
- ends with the interrupt of its own request: Esc for the Turn, a stop for an agent or a workflow, all of them when the shell is left;
- ends with the request's error when the switch is turned off or no account is left.

A sub-agent's watchdog against a silent request does not count the pause as silence.

**Whose pause it is.** A sub-agent that a call waits for runs on a thread and an interrupt of its own. That interrupt knows who waits for it: the Turn of the call, as long as it does, or in the shell the sub-agent that launched it or whose message started it, which ends after it. So whatever the running Turn waits for shows its pause as the Turn's, with the row, the key and `/connect`. Esc ends the wait of all of it, and the stop of one agent that one's alone. An agent that goes on in the background by itself takes its pause along. No Turn waits for a workflow, whose call returns at once.

**Leaving during a pause.** A pause is a point to hand over at. Left and `/background` leave the shell at once, during a paused summary too, and do not wait for the reset nor for the ten seconds that running work gets. The rules for running work hold ([ADR 0089](0089-run-background-sessions-under-one-transient-service-per-profile.md)): the background Session answers the paused Turn again, a sub-agent in its foreground begins again, and the agents in the background end and are told of. "Move to background" in the question at exit hands over the same way. A prompt that waited for the summary goes along and so do those queued meanwhile, in their order, where the reference leaves the queue behind with `/background` and at exit: here they would wait for hours. One given with `/background` comes last, after the paused Turn. Where a command or a picture is queued, which cannot go along, Left says so and stays, and `/background` with a prompt takes its turn behind it. The same holds while a Provider is not reached after a limit.

**The account goes with the Session.** A background Session starts on the account or the API key that its Session is on, not on the saved default, and waits there as the shell did. What goes along with a hand-over names it by its identifier in the credential store, never by a secret, and the Session's own process keeps it up to date in the job's folder, so that one started again stays on it. It is taken before the first request and nobody is asked about it, for nobody is there and the conversation went to that account before. It is no choice of the person's: the next limit moves the Session on. An account lent to one Model is not named: the background Session finds one again at the first refusal of that Model. An account that is saved no longer leaves the default, and then the question comes as it did. All of this holds while the switch is on; without it a background Session starts on the saved default.

**What wakes by itself.** A Turn that a message, a monitor or a scheduled wake-up starts, and an observer's delivery, move and wait as every other request. A delivery that waits is no Turn's: no Turn goes on for it, and the shell can be left.

The tokens of a tool server's result are counted on the account in use. That request neither moves nor waits: without an answer the count is estimated, as before.

**A reset that is missing or proves wrong.** The account is tried again after one minute, then two, four and so on, up to thirty, for each refusal in a row, or at the reset the reply names when that is later. Refusals of requests that went out before the last one was noted count as one. A reply resets the count.

**Without a person** (print mode, stream-json) the move works where the user's settings turn it on, and its line goes to stderr. Nothing waits: when all accounts are used up the run ends with the error that came last, the limit's or that an account could not be reached. A Session that a background worker hosts is a shell's, which a person can open, and waits.

**The error's own words.** An error at an account's limit names the limit and its reset when the reply gave them, with the switch and without: `API Error: Request rejected (429) · <the Provider's message> The account's weekly limit is reached. It resets 30 Dec 02:00.` A Provider's message that tells the time already is not told it twice.

This amends ADR 0009, whose retries stay with one destination: under the switch a request may go out again to another account, which is no retry and takes none of the retries' count.

**Amended 2027-01-01 (the answers to the question about another account).** A Session taken up again on another account than the one that received it last is still asked about in the shell and refused in print mode. The answers are those of f04-provider-access-and-models/R70: `--allow-account-switch`, `--fork-session`, `RYUZI_DISABLE_ACCOUNT_DIALOG` and "do not ask again". The switch stays what it is, a standing yes between the saved subscriptions of one Provider, and nothing moves from a subscription to an API key by itself.

## Options not chosen

- **A Combo made of the accounts behind the scenes.** It would change `/model`, the effort rules and the title of a plain Session, and a Combo neither moves sub-agents nor waits.
- **A setting for all Providers at once.** The consent is about who receives the conversation, and that is a Provider's accounts.
- **Going back to the first account after its reset.** Each change of account drops the other one's reasoning and its prompt cache.
- **Pulling every running agent along when the person chooses another account.** It would drop the reasoning of agents that work, for nothing.
- **A wait in print mode.** Nobody is there to stop it, and a script expects an end.

## Consequences

- A Session taken up again starts on the saved default, as after a choice for one Session. When that is another account than the one that received it last, the shell asks and print mode refuses, unless one of the answers of f04-provider-access-and-models/R70 was given. So does the shell of `--bg --resume`, which takes up a Session that a shell left and did not hand over.
- The reference's `autoContinueAtUsageLimit` (f04/R54) stays unmeasured. When it is built it takes the same wait.
- A weekly limit of every account can mean a pause of days. The row says until when, and the person decides.
- An account's remembered limit is trusted until its reset, as in a Combo (ADR 0062), or until the account gives a good reply. A reset credit that lifts it earlier is taken up by choosing the account in `/connect`.
- A Claude account that takes over within a tool round gets the round without the other account's reasoning blocks (ADR 0062). There that is the rare case and here the usual one, for a limit is mostly met by a tool's follow-up. By Anthropic's documentation (platform.claude.com, read 2026-12-27) it is the safe way: with adaptive thinking the last assistant turn may start with any block (`build-with-claude/extended-thinking/migration`, "Handle responses with no thinking"), and a turn whose thinking blocks were all dropped loses that reasoning, for which the page on thinking with tool use names no error, while dropping some blocks of a run is a 400. The blocks of one reply have one origin, so they go or stay together.
- That documentation says on preserved thinking that continuing a conversation from another organization can get a 403 "in Claude Code and the Claude Agent SDK", and not what triggers it. A 403 of an account that a limit just moved the request to passes it over for that Model, so the request goes on elsewhere or waits. Once that account has answered the Model in this run, or where the person chose it, a 403 ends the request.
- Results of the hosted web search are refused when another organization replays them. Ryuzi keeps only their titles, links and text, in the tool's result, so none is replayed.
- Open: none of these three was tried live.
- Open: whether Claude or ChatGPT ever sends the proof of a limit on a mere burst. ADR 0062 says that Claude does not; no live 429 was looked at.

## Evidence

- No recording: the reference has no second account.
- That a Claude reply says that it is on extra usage: static reading of the reference 2.1.201 (`isUsingOverage`, `overageInUse`), not measured.
- The proofs are named in the ledger row of f04-provider-access-and-models/R68.
