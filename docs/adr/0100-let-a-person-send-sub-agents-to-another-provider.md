# 0100. Let a person send sub-agents to another Provider

- Status: accepted
- Date: 2026-12-27
- Decided by: the orchestrator, in the task that asked for it, for the question, its two answers and how long a yes holds; the rest is the agent's call
- Kind: deliberate difference
- Deviates from reference: yes: the reference serves one vendor, so none of its sub-agents runs on another Provider and it asks nothing of the kind
- Spec: f12-background-and-delegated-work/R12; f12-background-and-delegated-work/R66; f04-provider-access-and-models/R50
- Amends: 0010; 0075; 0096
- Amended by: none
- Superseded by: none

## Context

A sub-agent's Model can name another connected Provider: an agent file's `model: openai::<id>`, or a workflow's `agent(prompt, {model: 'openai::<id>'})`. The shell refused both as print mode does, "needs your confirmation, which a sub-agent cannot ask for", although a person sits at the shell and was never asked.

[ADR 0010](0010-credentials-rejected-prompts-headless-consent-and-journal.md) and [ADR 0075](0075-release-history-to-another-provider-only-after-explicit-consent.md) let history reach another Provider only after consent. What a sub-agent sends is not the conversation's history: it starts from its task and its own instructions. It still carries what the conversation's Model wrote for it, and the files and the output it reads.

A sub-agent's requests went out on what answered the Turn that launched it, so a Model of another Provider had nowhere to go but there. ADR 0096 let a sub-agent that a message resumes take the Model of the Turn that resumes it when the conversation had changed its Provider, which sent the sub-agent's conversation so far to a Provider it had not been sent to, with no question.

## Decision

**The question.** In the shell, a sub-agent whose Model resolves to another connected Provider waits, before anything is sent, while the consent panel of `/model` asks. It names the Provider and the Model, the sub-agent by its type and description or as a workflow's by its label, and what goes there: its task and instructions, the messages sent to it, and whatever it reads and gets back from its tools. The answers are to allow that Provider for sub-agents in this Session, or not to send. Not sending has the focus and is what Esc chooses. Up or Down and Enter answer it, and no digit does, unlike the panel of `/model`: this one opens by itself, so a digit can be meant for a prompt. It opens once the shell has had no key for 1.5 seconds, whatever took the last one, and what is written in the composer stands again after the answer. While the `/export` dialog or another panel is open it waits for that to close.

**A yes** holds for every sub-agent on that Provider, directly started, nested, a teammate or a workflow's, on the account in use there when it was given. It is kept in memory only. It ends with the Session (`/clear`, `/resume`, the end of the process), with a logout of that Provider, and when another account of it is chosen, which is another recipient as it is for the conversation. A sub-agent that still runs there then sends nothing more, and neither does anything it started: what they all go out on carries the route, and each request asks again whether it is open. So does each further attempt at one: the one after a wait for a limit or a lost connection, which the end of the yes cuts short, the follow-up of an empty reply, and the same request without a refused picture. A reply that comes already is still read. Another Provider asks for itself. Sub-agents that wait for the same Provider share one question, which goes when the last of them is stopped.

**A no** refuses the calls that wait for it, with a reason the Model can act on, and holds for that Provider: for the agents of a workflow until that run and its agents have ended, and for a call outside a workflow until the person's next prompt. What comes under it is refused at once, with the same reason. Without that a workflow of a thousand agents asks for each next batch, and its person can only say yes. Another run asks for itself, and a yes given meanwhile, which is for every sub-agent, goes before a no. Ctrl+C on the question is a no that also stops the workflow runs that wait for the answer, as `x` on their rows does, so the shell can always be left with the usual presses.

**Without access nothing is asked.** After a logout of the Provider no yes could let a sub-agent go there, so what a workflow that goes on starts next, and what waited for the answer at the logout, is refused at once with how to log in again, until a login. The same is told after a yes whose Provider has no usable key any longer: it is never told as the user's no.

**Only a person's answer gives it.** No permission mode, bypassing permissions included, no allow rule, hook or setting, and no Model. The question is no permission question: nothing that answers those sees it, and the answer is taken from the panel's keys alone. Where nobody can answer, the refusal stays as it was, word for word: in print mode and stream-json, and, in the shell's own words, in a Session that a background worker hosts and in `dontAsk`. A sub-agent that asks nobody because a definition names `dontAsk` (F12 R14) is refused in those words too, for what it starts on another Provider, although a person sits at the shell; its message to a sub-agent that ran there is refused as after a no.

**Where a sub-agent goes is its own.** Its requests carry the route that the yes opened, the Provider and its account, and never fall back to the Turn's: without a route they are not sent anywhere. Its WebFetch helper, its progress summaries and what it starts itself go the same way, also a sub-agent that runs within its calls and one that a teammate's sub-agent starts, whatever Provider the teammate is on. The effort, tools format, limits, reasoning filter and price are those of the Provider that gets the request. Its metadata and its rows name the Model with that Provider, `openai::<id>`, as do those of what it starts there. In a Combo the Provider is left out only when it is one of the Combo's targets. A refusal or a limit there ends the sub-agent and nothing else, and a refused key (a 401 or a 403) is told with that Provider's name. A sub-agent of such a sub-agent resolves a Model family on that Provider, and goes back to the conversation's own Provider without a question.

**What carries the conversation's history is never sent by this yes.**

- The conversation itself needs the consent of `/model`, which is asked and kept apart.
- A fork carries the conversation so far. It names no Model and goes where the conversation goes.
- An observer is sent what the watched conversation does. A type of another Provider leaves it on the conversation's Model, as one that cannot be resolved did, also where it watches what a sub-agent on that Provider started, and also once `/model` has taken the conversation away from the type's Provider. The observer of a sub-agent goes to no Provider that the conversation came to after that sub-agent had started: the question of `/model` says nothing of what the sub-agents did, and none is asked once `/clear` has emptied the conversation. The main conversation's own observer goes along with it when the person lets it go to another Provider, also with what comes while it is still at work on the one before. A conversation that a rewind emptied begins on another one with no question, so it gets observers of its own there, as after `/clear`.
- A sub-agent's own conversation goes back to the Provider it ran on, and to no other. ADR 0075 asks for consent when history reaches a different Provider, and this way it never does. When the Provider it ran on is not the conversation's own, resuming it needs the yes for that Provider, and the question says that it goes on with its conversation there. That holds whoever's message resumes it, the conversation's or another sub-agent's on any Provider. It holds for a teammate that a message starts again too, which after a no stays as it was left. This replaces ADR 0096's sentence that such a sub-agent takes the Model of the Turn that resumes it. A Combo is exempt for the sub-agents that started in it: its targets are the user's own choice for all of the conversation (ADR 0062). One chosen once the conversation was emptied is no choice for what ran before that: such a sub-agent goes back to where it ran, and needs the yes unless that Provider is a target too.

An agent file's Model and a workflow call's Model work alike. The Agent tool's own `model` member keeps its four families.

**Amended 2026-12-28 (an emptied conversation whose earlier work still reports).** The orchestrator decided this in the task that asked for it, by the owner's delegation. The sentences above that say that nothing is asked once `/clear` or a rewind emptied the conversation hold only while nothing from before has anything to report. What began in a conversation and is told to it later holds its words or output, and goes where the conversation goes. So a conversation goes to another Provider by the person's yes alone, also when it is empty, while one of these is still to come:

- Of an agent, which is a background sub-agent, a workflow, a teammate or an observer of the conversation's own: its end, also of one that the person stopped, a message or a report. A workflow starts its later agents where the conversation went.
- Of a background command or a monitor, the notice with the description that the Model gave it, and with what a monitor's command printed. Of a call of a tool server, the notice with its whole answer.
- Of a job that the Session alone keeps, a Cron job or the wake-up of a loop, the prompt that it runs.
- What waits for the next prompt: the stop of a workflow or of a tool server's call, the lines of a file that a rewind wrote back, and a wake-up whose time passed.

A folder that the person added is asked about in no case, nor is a durable job of a Session that this shell never had in hand (amended 2026-12-29 below).

- It is the question of `/model`, which says besides that earlier work still reports, that this can go there before the next prompt, and that a workflow goes on there. A conversation with history is told so too while something is still at work. A no leaves the Model, the account and the Combo as they are, and what comes while the question stands waits for the answer.
- It holds for every way to another Provider: `/model` with a name or from its list; a Combo with a target on a Provider the conversation is not on, which names those Providers; and a login after the conversation lost its Model, by a logout or a removed account, which then gives the conversation no Model of its own accord, as with history, so that `/model` asks.
- `/clear` ends the team and what the conversation's own observers still had to report, so neither is asked about then.
- Nobody is asked anew where nobody can answer: print mode chooses its Model at the launch alone, before anything runs.
- `/resume` stays on the conversation's Model and ends what was at work, and the fallback Model is used on the conversation's own Provider alone, so neither takes anything along.

**Amended 2026-12-29 (durable jobs).** The orchestrator decided this in the task that asked for it, by the owner's delegation. Until then no durable job was asked about, since it belongs to the project, whose next Session runs it on any Provider. Its prompt holds the conversation's words all the same. So a durable job that is still to run, or was missed and is still to be told of, counts as a job that the Session alone keeps does, when a Session that this shell has or has had in hand made it. It is the same whether the shell left that Session by `/clear`, by `/resume` or in another way, and in which Session the person asks for the other Provider: the job goes on running in this shell, on the Provider that the conversation in hand is on. The file of jobs names the Session that made each one, which is how they are told apart. A job of a Session that this shell never had in hand raises no question, whichever day it is from, nor does one whose file entry names none, though each still runs in this shell on that Provider. A shell opened later knows no more which Sessions this one had in hand. An earlier wording of the same day left out the jobs of a Session that `/resume` had left.

## Options not chosen

- **A permission rule or a setting that allows a Provider.** It would be the standing consent ADR 0010 keeps to a person, and a repository could carry it.
- **A yes for one sub-agent alone.** A workflow of ten reviewers would ask ten times, and a person who answers ten times reads none of them.
- **The permission prompt for the question.** Rules, hooks and modes answer that prompt, and its third choice writes a rule.
- **Keeping the yes with the Session on disk.** A Session taken up again, perhaps by another process or on another day, would send without anyone being asked.
- **Asking whether a sub-agent's conversation may move to the conversation's new Provider.** It is a second kind of question for what the sub-agent can do where it already is.

## Consequences

- A workflow agent that waits for the answer holds its place among the agents its run executes at once.
- A workflow goes on through `/clear`: its agents on another Provider are refused from then on, and new ones ask in the new Session, or stay refused when its person said no.
- A person who refused a workflow by mistake has it run again: the same run asks no second time.
- A background Session cannot tell whether someone is attached to it, so it refuses also while someone is.
- A person who writes on and on is not asked until a pause, and the sub-agent waits as long. A key read before the panel has stood for a moment does not answer it, as in the panel of `/model`, and is lost to the draft. Here that holds for Esc and Ctrl+C too, which in that panel cost nothing: a no lasts, and Ctrl+C stops the runs that wait. Such a Ctrl+C does nothing else either, and the next one works.

## Evidence

- Against two mock Providers on a pseudo console: `apps/cli/tests/terminal_agent_providers.rs`.
- The yes, its end, how long a no holds, the shared question, what is sent and what a resumed sub-agent does: `crates/ryuzi-engine/src/application/chat/elsewhere/tests.rs`.
- The question's keys and how it waits for a draft: `apps/cli/src/adapters/input/tui/tests/subagent_recordings/elsewhere.rs`.
- A message of another sub-agent, and the first Turn of a Session that was handed over or that a due job starts: `a_sub_agents_message_resumes_another_on_the_provider_it_ran_on`, `a_turn_taken_over_unanswered_refuses_another_provider` and `a_turn_of_a_due_job_refuses_another_provider` in the same file.
- A sub-agent that asks nobody: `a_sub_agent_that_asks_nobody_starts_none_elsewhere` and `a_sub_agents_message_there_after_the_yes_ended_needs_another` in the same file.
- A sub-agent from before the conversation was emptied and put on a Combo: `a_combo_takes_along_no_sub_agent_from_before_it` in the same file.
- What a yes leaves as it is, and a sub-agent that its call waits for: `a_yes_loosens_no_permission_mode` and `a_sub_agent_its_call_waits_for_goes_elsewhere_after_the_yes` in the same file.
- An observer of what a sub-agent elsewhere starts: `an_observer_of_what_a_sub_agent_elsewhere_starts_stays_with_the_conversation` in the same file. One whose type names a Model of the Provider that the conversation left: `an_observers_own_model_is_left_when_the_conversation_changes_its_provider` in `apps/cli/src/adapters/input/tui/tests/subagent_recordings/observers.rs`. One of a sub-agent, after the conversation went to another Provider: `a_sub_agents_observer_follows_the_conversation_to_no_other_provider` in that file. One at work while the conversation goes to another Provider: `a_digest_that_waited_goes_where_the_conversation_went` there, and one of an emptied conversation: `an_emptied_conversation_takes_no_observer_to_another_provider`.
- An emptied conversation whose earlier work still reports, in `apps/cli/src/adapters/input/tui/tests/subagent_recordings/`: each kind of agent in `emptied.rs`; commands, monitors, calls of tool servers, jobs, durable ones too, and what waits for the next prompt in `emptied_work.rs`; the list of `/model`, a removed account, `/resume`, the fallback Model and what comes while the question stands in `emptied_doors.rs`. A workflow, against two mock Providers: `a_workflow_from_before_goes_elsewhere_by_a_yes_alone` in `apps/cli/tests/terminal_agent_providers.rs`.
- Who may be asked: `only_a_persons_yes_lets_a_sub_agent_go_to_another_provider` in `crates/ryuzi-engine/src/domain/release.rs`.
- The refusals that stay: `a_qualified_model_of_another_provider_still_needs_consent` in `apps/cli/tests/tool_loop/agent_model.rs`.
- No recording: the reference has no second Provider.
