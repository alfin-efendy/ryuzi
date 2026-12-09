# P20: Approve or deny a particular Action

ID: P20

Status: ready-for-agent

Milestone: M4

Families: F05, F08, F09

Seams: S1, S2, S3, S4

Requires gates: D0, M2

Predecessors: none

Clearance: recorded

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). Wave 9's clearances cover only the entries their files name, each with its narrowed and unverified parts: [P20.json](../clearances/P20.json) (the print tool loop), [P20-settings-rules.json](../clearances/P20-settings-rules.json) (settings rules at the decision, print mode), [P20-interrupt-during-tool-call.json](../clearances/P20-interrupt-during-tool-call.json) (the interrupt during a tool call), [P20-tool-blocks.json](../clearances/P20-tool-blocks.json) (tool blocks in stream-json) and [P20-interactive-prompts.json](../clearances/P20-interactive-prompts.json) (the Bash prompt, its session rule, Esc during a call and the tool rows; amend, the mode cycle, the Edit prompt's rows, the ask-rule prompt and plan mode unverified there). Every other P20 entry stays blocked on its own clearance.

## Delivery

- [ ] Present a harmless fixture Action, change its target while pending, then deny it. The changed Action needs its own approval; compare actual effect and correlated result.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C05](05-characterize-turn-streaming-and-interruption.md), [C08](08-characterize-action-authorization.md), [C09](09-characterize-settings-and-policy.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M2.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-09, owner rulings under delegation: [ADR 0041](../../../docs/adr/0041-ask-and-approve-plans-without-the-hosted-check-or-auto-mode.md) (D39) fixes interactive plan mode. P20 clears it against `plan-mode-120x40.json`, masking the base-URL notice, the auto-mode choice and what follows it.
- 2026-12-09, wave 9 (workflow under owner delegation), on p20/w9-p20-tool-loop-approvals, built on p08/w9-p08-merge-main-and-verify (P08's integration is pending with the owner):
  - Tests first in 5a48a58; the print tool loop, permission modes, settings rules, stream-json tool records and the print interrupt in 1292fc0; the schema conformance the differential found in 151ab6c; the shell's tool loop, Bash prompt, session rule, Esc during a call and tool rows in 6584d7a.
  - Print differential: evidence dc630df2-1c9b-4607-a3f3-59644dfdd214, checking 151ab6c's tree (26 cases, one run per side). Every case matched with ADR 0025's identity substitution except its deliberate differences (dontAsk's guidance prose, no auto choice in the parser error, plan mode without the hosted check).
  - Interactive differential: evidence c9c04ec2-e42f-4761-8490-43e294c400f9, checking 6584d7a (bash-prompt-deny-120x40's Esc steps). Matched except the auto-mode choice (ADR 0025), the amend hint (amend not delivered) and the idle footer's mode indicator (ADR 0025's default mode).
  - Unverified, with reasons in the clearances: Tab to amend (so the Delivery item for a changed target stays open), Shift+Tab's mode cycle, the Edit prompt's rows (its preview is P22's), the ask-rule prompt's rows, interactive plan mode and ExitPlanMode (ADR 0041), the help row without auto, inline --settings, the settings schema notice, the timed tool rows, and differentials for bash-repeat-approval, esc-during-tool-call and thinking-and-tool-blocks. Four Measurement items raised for C08 in this commit.
- 2026-12-10, wave 9 fix round (workflow under owner delegation), on the same branch, for the parity check (evidence 61488211-c61f-4abc-af5f-506be06e21b6, checking 70a8986: bash-repeat-approval-120x40 mismatched) and the standards and spec reviews of 70a8986:
  - 7bb3f11: a wildcard rule or acceptEdits no longer allows a Bash part with an expansion, a substitution, a file redirection, a brace or a home-directory word, and a lone & splits a command; once a call is refused or interrupted, each later call of the reply gets the cancellation, and a reply holding tool uses that stopped otherwise gets the missing-result text; choice 2 for a path names the folder (the path once it exists) and adds it to the Session's working directories, announced by the next request's environment update; the rule input's cursor cell; stdout's leading blank lines dropped; the shell starts in the default mode only; Ctrl+Break during a print tool call ends the run with no record and exit 0, and the tests raise Ctrl+C through a helper attached to the run's console; the job holds a command before it starts and ends with Ryuzi; Edit works on bytes; read tracking ignores case; no tools without a workspace; help's --permission-mode row without auto (ADR 0025); the tests run behind the git egress guard. 8b68458: the transcript keeps the comparator's rows above the prompt.
  - Differential: evidence d91dcc5f-e652-42af-95e4-73acf43b8358, checking 8b68458. bash-repeat-approval-120x40 (ping and path cases) now matches at every settled step, with the environment update in the same requests as the comparator's; deny-esc, deny-no and the digits match; edit-digits, esc-tool, esc-tool-early and blocks differ only in narrowed rows; 104 of 107 print cases match and the 3 narrowed differ as narrowed, the Ctrl+C interrupt included. One Ctrl+Break run in a tool call (an observation) shows the comparator writing the killed command's tool_result before exiting; Ryuzi does not (narrowed).
  - Recorded in the clearances: the ask-rule rows, the rule-denied rows and the Edit prompt's ' (shift+tab)' as not delivered; the Write prompt and other tools' prompts as Ryuzi's own layouts; typing into the rule input and the start modes as unverified. Contested: conform stays where the stream's records need it (P20.json). Five Measurement items raised for C08 in the record commit (d048f43).
  - Checks at d048f43 (evidence d91dcc5f-e652-42af-95e4-73acf43b8358): fmt, clippy -D warnings and cargo test pass (453 passed, 80 ignored); the live Ollama lanes stream_json 2 and print 1 pass; under the serial lock every pseudo-console lane passes, terminal_default_renderer's 13 (queued_composer_keys included) and terminal_help's 11 with the new help row among them.
