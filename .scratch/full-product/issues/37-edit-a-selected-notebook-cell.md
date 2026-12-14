# P23: Edit a selected notebook cell

ID: P23

Status: ready-for-agent

Milestone: M4

Families: F08

Seams: S4

Requires gates: D0, M2

Predecessors: P22

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P22: Preview and apply a file change](36-preview-and-apply-a-file-change.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [x] Preview an edit in a disposable notebook, accept and reopen it; other cells/metadata survive. Reject a changed or invalid target without writing.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C08](08-characterize-action-authorization.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P22](36-preview-and-apply-a-file-change.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-14, parity batch on fix/p23-notebook, built on 59fa483. NotebookEdit and the notebook Read compared with the comparator beyond the two first fixtures (evidence 246c6789-82a4-4a7c-b276-f55cb5a52f3c and b8fe8784-28b5-4b13-abf6-81ead79bac70). New evidence: 552e0f90-847a-4c06-a515-5fa6ca2e245d.
  - Measured: 27 print runs of the comparator (168 tool calls) and 6 interactive runs at 120x40, each once, against a loopback mock with an isolated profile. The same runs on Ryuzi at 59fa483 differed in 210 places of the print runs (tool results and files left); after the change 6 remain, all recorded below. The rules are written out in `expected` of fixtures/authorization/notebook-edit-more-print.json and notebook-edit-more-120x40.json.
  - Rules found, and what Ryuzi does now (before the change in brackets):
    - Cells without `id`: the Read names them `cell-{n}` by position from 0, and `cell-{n}` names that cell in an edit when no cell has that id, in a notebook with ids too. [The Read refused such a notebook as invalid JSON; `cell-1` was not found.]
    - Outputs: under a code cell the Read gives a stream's text, the text/plain of an execute_result or display_data, an error as `{ename}: {evalue}` with its traceback, and one line for an output of another type; execution_count is not shown; a raw cell and a cell with no type get a `<cell_type>` tag; a code cell gets a `<language>` tag when the notebook's language is not python; a source may be one string or a list; outputs of more than 10000 characters are replaced by one line that names the jq command. [Only the sources and the type tag of a cell that is not code were shown.]
    - Broken shapes: a file that is not JSON keeps the fixed sentence and Ryuzi's own JSON reader's detail (decided before this batch; the tests replace the comparator's detail). JSON with no cells array, or a cell that is not an object with a string or string-list source, fails with 'Notebook file is not a valid Jupyter notebook (…)'. A notebook with no cells reads as '(Read completed with no output)'. A folder named *.ipynb fails with the bare EISDIR text. [A JSON document that is not a notebook got the invalid-JSON sentence, as did a notebook with a byte order mark; a notebook with no cells read as an empty text; the folder's error named its path.]
    - Read with offset and limit: both are ignored. Cells that come to more than 256 KB as compact JSON fail with 'Notebook content ({size}) exceeds maximum allowed size (256KB). …'. [The cells were returned whatever their size.]
    - `cell_type` on a replace: accepted and set. A cell that is then code gets execution_count null and outputs [], a markdown or raw cell loses both. [Refused as invalid input.]
    - Insert: after the named cell, or first when `cell_id` is missing or empty; `cell_type` is required ('Cell type is required when using edit_mode=insert.'); the new cell has an 8-hex-digit id from format 4.5 on and none before it ('Inserted a new cell with {source}').
    - Replace and delete of a code cell with outputs: a replace clears outputs and execution_count, other keys stay; a delete removes the cell whatever it holds and ignores `cell_type` and `new_source`. [A replace kept the cell's outputs and execution_count.]
    - Input checks, in this order, none a denial: extension exactly `.ipynb`, checked on the path alone (UPPER.IPYNB is refused, though the Read reads it as a notebook); insert without `cell_type`; not read; changed since the Read; the cell. A file removed after its Read fails with the ENOENT text. A relative path is taken from the working directory. [A path with another extension or none was refused as invalid input, and UPPER.IPYNB was read as text.]
    - Written form: one-space indentation whatever the file had; a final line break only if the file ended with one; CR LF kept when the file's first line breaks are mostly CR LF; a byte order mark kept; characters outside ASCII written as they are; numbers as JavaScript prints them; keys that are whole numbers first in their object; the other cells' source lists stay lists. [A CR LF notebook was written with LF, and one with a byte order mark could not be read.]
    - Rules and modes: a deny rule `Edit({path})` refuses after the input checks with 'Permission to edit {path} has been denied.', listed as a denial; `NotebookEdit({path})` rules match nothing, as deny or as allow; an ask rule `Edit({path})` asks in acceptEdits; an ask rule `NotebookEdit` asks with the tool's name; allow `NotebookEdit`, `--allowedTools NotebookEdit` and allow `Edit(*.ipynb)` run it in the default mode; outside the working directories acceptEdits asks and bypassPermissions runs it; dontAsk and plan refuse with their own texts.
    - Interactive: the prompt names the operation ('Replace cell contents', 'Insert new cell', 'Delete cell') with ' ({cell_type})' when the call names a type; a delete previews the cell's source and asks 'Do you want to delete this cell from {file}?'; a replace shows every changed line with three lines around it, runs parted by ' ...', and nothing of a long preview is left out (a prompt taller than the screen scrolls, with '↑ {n} more lines'). No leaves 'Rejected delete {file} at cell {id}' alone for a delete, and 'Rejected replace cell in' or 'insert cell in' with every line of the new source for the others. A call that ran leaves 'Updated cell {id}:' and every line of its new source. A denied notebook leaves 'Error: Permission to edit {path} has been denied.' under its call's row.
  - Tests, all run on the changed code: unit tests in src/domain/notebook.rs (names starting `notebook_`) and in src/application/tools.rs (`notebook_edit_checks_its_schema_then_path_cell_type_read_and_file`, `notebook_edit_runs_and_the_notebook_reads_back_with_its_other_cells`, `notebook_edit_meets_its_rules_after_its_input_checks`, `notebook_read_reports_no_cells_a_folder_and_cells_over_the_limit`); tests/tool_loop.rs `print_notebook_read_shapes`, `print_notebook_read_large`, `print_notebook_edit_inputs`, `print_notebook_edit_written_form`, `print_notebook_edit_paths`, `print_notebook_edit_rules`, `print_notebook_edit_modes`, which run all 27 cases of the print fixture and compare every tool result and every file byte for byte; tests/terminal_shell.rs `notebook_edit_more_prompts_and_rows` (pseudo console), which runs the five cases of the interactive fixture. The run before the change is kept as the log p23-notebook-red (10 failed).
  - Recorded differences, left as they are: the detail after the invalid-JSON sentence; a schema refusal's issue and its ToolSearch note (Ryuzi answers 'InputValidationError: NotebookEdit failed due to missing or invalid input'; ADR 0025, ADR 0053); an image/png output is an image block in the comparator and is left out by Ryuzi; a Read that ran returns one string where the comparator sends a list of blocks; the guidance after the don't-ask sentence is Ryuzi's own; below the 256 KB limit the comparator asks the provider to count the tokens before it returns the cells, Ryuzi does not; the reminder after silent calls and the default mode's footer row, as in the first fixtures.
  - Unverified: a notebook the token count refuses; the limits for a notebook file as a whole; UTF-16 notebooks beyond the one refusal measured; image/jpeg outputs; an ask rule `NotebookEdit({path})` (taken to match nothing, as the deny and allow forms do); the transcript rows of a dontAsk or plan refusal and of the attachments failure in the terminal; a relative path in the prompt; two rows above a prompt that fills the screen, where the comparator leaves blanks and Ryuzi shows the transcript's row (recorded as undecided in the interactive fixture); second runs of every case; other terminal sizes; a resumed or forked Session.
  - Delivery box 1 is ticked: the preview, the accepted edit and the file left are compared in `notebook_edit_more_prompts_and_rows` and `notebook_edit_preview_reject_retry_and_accept_edits`; the Read after an accepted edit and the other cells' outputs and metadata in `notebook_edit_runs_and_the_notebook_reads_back_with_its_other_cells`; a changed target in `print_notebook_edit_changed_on_disk_after_read`, an invalid one (not JSON, a missing file, a cell that is not there) in `print_notebook_edit_default_mode` and `print_notebook_edit_accept_edits`, each with the files compared afterwards. Box 2 stays open: reopen and fork of a Session, process cleanup and a duplicate effect were not compared for this entry.
- 2026-12-14, the owner's live test on three Providers: asked to change a cell, the Model edited the notebook file as JSON through Bash and Edit, because the NotebookEdit schema was deferred and nothing loads a deferred tool yet. The file came out right; the prompt and the rows of this ticket never appeared, and the delete prompt could not be tried. Since `36a8f32`, NotebookEdit is offered directly until P53 ([ADR 0056](../../../docs/adr/0056-offer-deferred-tools-directly-until-tool-search-exists.md)), and the requests of an interactive Session and of a print run are checked for its schema. The live rerun of these steps is the owner's.
