# P53 ToolSearch: what the comparator does

Evidence `727c8742-0359-4eaa-b297-74e782f36636`. Comparator 2.1.337, offline, mock Provider, built-in deferred pool only, one run per case. The fixtures record the comparator only.

## Scenario 1: selection, repeat, unknown name, eager name, then a call

Fixture: `fixtures/context/tool-search-select-print.json`.

- Announcement: in `messages[1]` (role `system`), a paragraph of its own inside the environment text: the sentence "The following deferred tools are now available via ToolSearch. ..." and one name per line, sorted. Not in `system`, not in `tools`. Sent once; a search does not repeat it.
- Definition: ToolSearch is a plain entry of `tools` (name, description, input_schema; complete in the fixture).
- Result of a hit: `content` is a list of `{"type":"tool_reference","tool_name":…}`; a text block `Tool loaded.` follows in the same user message. Duplicates collapse, unknown names are dropped silently.
- Result of a miss: the string `No matching deferred tools found`, no error flag, no `Tool loaded.`.
- A repeated selection returns the reference again. Selecting an eager tool (`Read`) returns a reference to it and changes nothing.
- Next request: the matched tools are added to `tools`, complete, with `defer_loading:true`, in name order (14 entries become 16) and stay there.
- Discovery grants nothing: WebFetch called afterwards is refused for lack of a grant.

## Scenario 2: query forms and `max_results`

Fixture: `fixtures/context/tool-search-queries-print.json` (14 cases, one call each).

- Keyword `notebook jupyter`: NotebookEdit. `+cron create`: CronCreate, CronDelete, CronList. `+zebra create`: miss. Bare lower-case name `webfetch`: WebFetch.
- `SeLeCt:WebFetch, notebookedit ,NotebookEdit`: WebFetch and NotebookEdit once; the prefix and the names match without regard to case, names are trimmed.
- Empty query: a miss, not an error.
- `max_results` on query `cron`: omitted gives CronDelete, CronList, CronCreate; 0 a miss; -1 the first two; 1.5 one; 2 two; the string `"2"` is accepted as 2.
- Missing `query` and a number as `query`: `is_error` with `<tool_use_error>InputValidationError: ToolSearch failed due to the following issue:` and the parameter line (exact text in the fixture).

## Scenario 3: interactive, default mode

Fixture: `fixtures/context/tool-search-120x40.json`.

- A hit and a miss draw no row at all; only the reply appears. A malformed call shows its error only in the transcript view.
- No prompt without a rule. An ask rule opens a "Tool use" dialog (rows in the fixture); Yes runs the search, Escape returns to the composer.
- A deny rule removes ToolSearch from `tools`; the deferred tools are then declared in full (27 entries), and a call of ToolSearch is answered "No such tool available: ToolSearch. ToolSearch is disabled for this session, in subagents as well as here."

## Scenario 4 with `/context`

Fixture: `fixtures/context/tool-search-persistence-120x40.json`.

- A discovered tool stays in `tools` in the next Turn and after `--resume`; the resume adds no announcement.
- After `/compact` the tool still stays in `tools`; a new system message says the earlier loaded tools' schemas are no longer in context and lists the deferred names again; a repeated search returns the reference again.
- `/context` showed no deferred row before the search, after it, or after the call.

## Scenario 6: switches

Fixture: `fixtures/context/tool-search-switches-print.json`.

- `ENABLE_TOOL_SEARCH=false`: all 23 tools declared in full, no ToolSearch, no placeholder, no announcement, no `advanced-tool-use` beta. Unset: scenario 1.
- `claude-3-5-sonnet-20241022`: no ToolSearch, 27 tools in full (TaskCreate, TaskGet, TaskList, TaskUpdate among them). A ToolSearch call still runs and its result is sent as the text `[Tool references removed - tool search not enabled]` plus `Tool loaded.`.
- A 400 naming `defer_loading`: retried once without one beta, same tools; ToolSearch stayed on.
- The `<functions>` text form appeared in none of the runs.

## Unmeasured

- `/context` with real token counts: the mock answers every count with 12 tokens, so the tool categories stay empty.
- The result sent for a ToolSearch call rejected at the ask dialog (no request followed the Escape).
- The 400 fallback on a recognized endpoint, and any path that yields the `<functions>` form.
- MCP tools, plan mode, `--verbose`, sub-agents, the other `ENABLE_TOOL_SEARCH` values (scenarios 5 and 7 and the trimmed parts of 2, 3, 6 and 8).
- Agreement between runs: each case ran once.
