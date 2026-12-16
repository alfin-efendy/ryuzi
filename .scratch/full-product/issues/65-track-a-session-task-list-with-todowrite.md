# P51: Track a Session task list with TodoWrite

ID: P51

Status: needs-triage

Milestone: M4

Families: F02, F06, F08

Seams: S2, S3, S4

Requires gates: D0, M2

Predecessors: P20

Clearance: pending

Integrated: pending

Blocked by: [P20](34-approve-or-deny-a-particular-action.md) and accepted comparator contracts for each mode under [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

Follow one Session’s checklist from the first proposal to completion. TodoWrite updates a list. It does not by itself start a Task or grant an Action.

- [ ] Characterize when the Model is offered TodoWrite versus TaskCreate, TaskGet, TaskList and TaskUpdate. Keep the latter tools distinct and record unavailable configurations.
- [ ] Submit two ordered updates with pending, in_progress and completed items. Compare displayed labels, activeForm, ordering, replacement, clearing and the correlated result at the recording Provider.
- [ ] Compare invalid input, cancellation, a second Session, a resume and /clear. Verify which list survives each transition and that a refused update leaves the previous list intact.

Contract tracks: [C02](02-characterize-terminal-input-and-restoration.md), [C06](06-characterize-session-lifecycle.md), [C08](08-characterize-action-authorization.md). Compare at the [approved seams](../spec.md#testing-decisions-acceptance-seams) and record remaining gaps in the [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-13. Initial scope from the rewrite request and a static reading of the 2.1.337 reference. Verify the tool surface, inputs and negative paths with project-owned fixtures before clearance.
- 2026-12-14, the task tools' offer is recorded in `fixtures/selection/task-tools-offer-by-model.json` (evidence `42837aea-c0a6-4970-a233-0eb59a22d155`). The comparator offers four deferred Task tools for one of the captured Models in both print and interactive mode. It offers neither family for the other tested Models with the switches unset. The enabling switch brings the four Task tools back for the measured print case. Disabling that family as well offers TodoWrite alone. Resuming that print Session with both switches unset did not expose either family. The earlier interactive-to-print resume and interactive resume remain unmeasured, along with task creation, reads, updates, the panel, reminders and repeated runs. Ryuzi's task tools remain open.

- 2026-12-14, The comparator announced TodoWrite as deferred and loaded it through ToolSearch with the todo tool enabled and the Task tools disabled (evidence `1e7bbbd2-940f-43b9-8bd4-7fe0b1f399c8`). Reordered, empty and all-completed lists and two entries in progress were accepted, while an invalid status, missing `activeForm` or a non-array list returned an input validation error. No list or `activeForm` appeared during or after a Turn, Ctrl+T made no visible change, and the print JSON contained only the reply as its result. The next prompt carried the calls in its history without a todo reminder, and `/clear` removed that history and deferred the tool again. The build follows at the end of the queue.
- 2026-12-16, built: TaskCreate, TaskGet, TaskList and TaskUpdate with the task files of a Session under the profile, kept across a reopen; the offer is decided for each request by its Model: a Claude name follows the comparator's fifteen families and the switches, a Model of another vendor gets the four by default ([ADR 0059](../../../docs/adr/0059-give-other-vendors-models-the-task-tools-by-default.md), the owner's ruling). Open: the task rows in the shell and the Ctrl+T view; after a reopen the next ID is one above the highest file, where the comparator keeps a high-water mark (unmeasured).
- 2026-12-17, the offer by Model name in print mode is now checked against the eight recorded Model names in `fixtures/selection/task-tools-offer-by-model-print.json` (`task_offers_by_model_in_print` in `src/application/tools.rs`); the rule itself, a fixed list of Model families, is unchanged.
