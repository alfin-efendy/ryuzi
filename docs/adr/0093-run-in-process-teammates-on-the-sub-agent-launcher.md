# 0093. Run in-process teammates on the sub-agent launcher

- Status: accepted
- Date: 2026-12-21
- Decided by: under owner delegation (ticket f12-background-and-delegated-work/27)
- Kind: parity (agent's call)
- Deviates from reference: no
- Spec: f12-background-and-delegated-work/R62
- Amends: none
- Amended by: none
- Superseded by: none

## Context

D13 gives both Clients one engine launcher for background sub-agents, and D24 puts in-process teammates on it: a teammate keeps waiting for messages between Turns where a sub-agent ends. The recordings `tests/fixtures/background/team-in-process-print.json` and `team-in-process-120x40.json` measured where the comparator has a team at all: it opens its session team only when it is interactive (`chunk-8wnzpmd9.js`, `initializeSessionTeam`). In print mode a named Agent call starts an ordinary sub-agent whatever `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS` says; the variable changes the offer alone.

## Decision

- **Who has a team.** With `RYUZI_EXPERIMENTAL_AGENT_TEAMS` set, the interactive shell has a team. Print mode has none: its Agent schema gains `name`, `team_name` and `mode`, and a named call runs as before. A named Agent call of the shell's main conversation starts a teammate, unless the call itself asks for an isolation, a working directory or a fork.
- **Ownership.** The Session owns one flat roster (`application/tools/team.rs`), shared by the main conversation's Actions and each teammate's. A teammate cannot add to it. Leaving the Session, by `/clear`, `/resume` or exit, stops every teammate and drops what waited for delivery. Teammates take no place among the sub-agents the concurrency limit counts.
- **Identity.** A teammate keeps one name, agent ID and Task ID from its launch to its removal, over all its Turns. A second teammate of a name, in any letter case, is called `name-2`. Its history, which a failed Turn's calls and results stay in, belongs to its thread, which runs on the launcher of D13 (`Launcher::detached`): its ends go to the team, not to the main conversation's Actions.
- **One Turn at a time.** A teammate runs one Turn at a time and reads nothing until it has ended. It then takes, in this order, what the user typed to it, one line a Turn, or everything that waits in its inbox, as one user message in the order sent.
- **Permissions.** A teammate's calls are judged against the Session's live policy, as a sub-agent's are, and it asks the user through the same channel, its dialog naming it. Whatever tools its agent type leaves it, a teammate is offered SendMessage, since nobody reads what it writes. Its own sub-agents run within their calls. A sub-agent, a teammate's or the lead's, sends to the team as itself, by its agent ID, so that nothing but the lead's own messages directs a teammate's work. No message of any agent is the user's approval. A refused question ends that call alone, not the Turn.
- **Idle and wake.** When a Turn ends with nothing waiting, the member turns idle and the lead is told once, with the reason (available or failed) and the last reply. When something waits, the lead is told the reply without a reason, or the failure as one, and the next Turn starts. A failed request ends the Turn, not the teammate. A message wakes an idle member with its history. A waiting teammate looks at its mail every 50 ms, where the comparator looks every 500 ms.
- **Who a send reaches.** SendMessage looks for the name as it is written, among the teammates and then among the sub-agents of the conversation (ticket 10), then for it in another letter case or spacing in the same order, and only then at the other Sessions of the machine (`chunk-xs97k5af.js`, `me`). An agent ID reaches its own agent, since no name can have the form of one. While a teammate and a sub-agent share a name, the listings give the sub-agent by its agent ID alone (`chunk-wyfs82a7.js`, `J`). A teammate is also found by its Task ID as it is written, and a teammate reaches the lead by `team-lead` or `main` in any letter case. A teammate's name and agent ID stay the conversation's own after it leaves, as `team-lead` is once there is a team: such a send that nothing here can take is refused, and never goes to a Session of that name. A send that asks for `notify_when_idle` delivers nothing to the team.
- **Delivery to the lead.** Messages and idle notices for the lead wait until no Turn of the main conversation runs, then start one Turn that carries them all, once.
- **Cancellation and release.** TaskStop and the footer's `x` cancel the member's thread and remove it; nothing is delivered to a removed member, and the lead gets no notice. The comparator also has an idle timeout behind a flag that is off; the roster has it as an option that no launch sets.
- **Not the print shutdown wait.** A teammate waiting for mail is not the bounded wait of print shutdown (ticket 69). Print mode has no team, so it waits for nothing of one.

## Options not chosen

Ending a teammate at its first idle and starting it again from its transcript was not chosen (D24). A team in print mode was not chosen: the comparator has none. Delivering to a busy lead between the steps of its Turn was not chosen: it needs the lead's Turn loop to take up mail, and the recording only measured a lead that was idle or whose Turn ended first.

## Consequences

Not built, and named in R62's ledger row: the resumption of a stopped teammate, the compaction of a long history between Turns, telling a teammate that a background command of its own ended, an interrupt of a teammate's running Turn from its view, the teammate's own transcript files and task records, the automatic claim of a task list's tasks, the shutdown and plan approval messages, pane hosts and the TeammateIdle hook.

**Note 2026-12-23 (shutting a teammate down, ticket f12-background-and-delegated-work/69).** The shutdown messages are built; the plan approval messages are not. A request to shut down waits in the teammate's inbox in memory, as other mail does, and is read by itself before it. An approval removes the member and cancels its thread, and the lead gets the approval; while another teammate remains, a later Turn of the lead tells that it has shut down. A rejection goes to the lead and the teammate goes on. Print mode still has no team, so it sends no shutdown prompt and bounds no wait. Evidence: [team-shutdown-120x40.json](../../tests/fixtures/background/team-shutdown-120x40.json) and [team-shutdown-print.json](../../tests/fixtures/background/team-shutdown-print.json).

**Note 2026-12-27 (what outlives a teammate's Turn, ticket f12-background-and-delegated-work/96).** Three of the items above are built. A teammate that was stopped, that approved its shutdown or that its idle time removed is kept with its run until the Session is left, and a SendMessage of the lead or of another teammate starts it again from that history, with the message as its next prompt; nothing tells it that it was stopped, and a teammate that has the name by then gets the message in its place. Once somebody is on the team again, that teammate included, the lead is told that one which approved its shutdown has shut down. A teammate is offered the Cron tools, unlike a background sub-agent: its job belongs to it by its agent ID, runs in it as a Turn of its own once it waits, and is dropped when due after the teammate left. The end of its own background command joins the results of its next tool round and wakes nobody. Its commands still end with its Actions when it is stopped, where the comparator's go on. Evidence: [team-lifecycle-120x40.json](../../tests/fixtures/background/team-lifecycle-120x40.json).

## Evidence

Fixtures `background/team-in-process-120x40.json` (cases t-life, t-busy, t-view, t-nested, t-nofork, t-names, t-perms, t-stop, t-kill, t-message, t-fail2) and `background/team-in-process-print.json` (cases off, on, names-on, names-off); comparator 2.1.337, sha256 prefix 22c67de30d21ccd5. The comparator's code: `chunk-8w67w3pp.js` (`handleSpawnInProcess`), `chunk-azkw7jhh.js` (`dt`, `it`, `$e`), `chunk-jweyq8hm.js` (`tb`, `JE`), `chunk-g998fret.js` (the Agent call), `chunk-nkgzbsyw.js` (SendMessage) and `chunk-v8n6x29c.js`. Offline tests in `apps/cli/tests/print/teams.rs`, `apps/cli/tests/terminal_teams.rs` and `crates/ryuzi-engine/src/application/tools/team/tests.rs`.
