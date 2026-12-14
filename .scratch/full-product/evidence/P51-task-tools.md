# P51 task tools: which family the comparator offers

Evidence `42837aea-c0a6-4970-a233-0eb59a22d155`. Comparator 2.1.337, offline, mock Provider, one run per case. Fixture for all cases: `fixtures/selection/task-tools-offer-by-model.json`. It records the comparator only.

Each case scripts one ToolSearch call `select:TodoWrite,TaskCreate,TaskGet,TaskList,TaskUpdate`; request 1 shows the offer, request 2 what the selection loaded.

| Case | In the tools array | Deferred (announced, loadable) |
|---|---|---|
| `claude-sonnet-4-6`, print | neither family | TaskCreate, TaskGet, TaskList, TaskUpdate |
| `claude-sonnet-4-6`, interactive | neither family | the same four |
| `claude-opus-5-5`, print | neither family | none of the five |
| `claude-opus-5-5`, interactive | neither family | none of the five |
| `gpt-4o`, print | neither family | none of the five |
| `gpt-4o`, interactive | neither family | none of the five |
| `claude-opus-5-5`, print, `CLAUDE_CODE_ENABLE_TODO_TOOLS=true` | neither family | the four Task tools |
| the same with `CLAUDE_CODE_ENABLE_TASKS=false` | neither family | TodoWrite alone |
| `claude-opus-5-5`, print, resumed once, switches unset | neither family | none of the five |

## Answers

- Which family: the older listed Model gets the four Task tools; the newer Model and the unknown Model name get neither. Print and interactive mode agree.
- Deferred or in the list: with ToolSearch on, an offered family is always deferred: named in the announcement, absent from `tools` until selected, then sent with `defer_loading:true`. (With ToolSearch off for a Model, the four are declared in full: see the `claude-3-5-sonnet-20241022` case of `fixtures/context/tool-search-switches-print.json`.)
- Switches: `CLAUDE_CODE_ENABLE_TODO_TOOLS=true` turns the four Task tools on for `claude-opus-5-5`; adding `CLAUDE_CODE_ENABLE_TASKS=false` swaps them for TodoWrite.
- Resume: a `--resume` in print mode with the switches unset does not bring the four tools. The earlier capture that showed them after a resume is not reproduced by a resume alone.
- Schemas: the definitions as sent for TaskCreate, TaskGet, TaskList, TaskUpdate and TodoWrite are under the cases' `observed.definitions`.

## Unmeasured

- A resume in interactive mode, or a resume of an interactive Session in print mode (the direction of the earlier capture).
- Creating, reading or updating a task; the task panel; reminders.
- Agreement between runs: each case ran once.
