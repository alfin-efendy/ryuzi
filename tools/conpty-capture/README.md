# conpty-capture

`conpty-capture` is the shared Windows pseudo-console harness for terminal characterization. It runs a program unchanged under a fixed-size ConPTY, drives it with scripted input, and records what a terminal would show after each step. It runs the comparator and a Ryuzi binary with the same scenario file.

REA's process capture is not used. On Windows it reports `capability_unavailable` because its adapter does not yet verify descendant cleanup.

## Build

```
cargo build --offline --release --manifest-path tools/conpty-capture/Cargo.toml
```

The tool is a separate Cargo package with its own empty `[workspace]`, so it is not part of the `ryuzi` build.

## Run

```
conpty-capture <scenario.json> <new-output-dir>
```

The output directory must not exist yet.

```
conpty-capture --render <output-bytes> <columns> <rows>
```

Runs no program: it prints, as JSON, the screen a terminal of that size shows after the bytes of the file, in the form of a step's screen. A test uses it to read what a command wrote to a pipe as a terminal would draw it.

### Process and environment

- The child gets an environment block built from scratch. It contains only the names listed in `inheritEnv` and the pairs in `env`.
- The child runs in a job object with kill-on-close. It is started suspended and assigned to the job before it runs.
- Any process still running after the last step is terminated with exit code `0xC0DE`. The result marks this as `terminatedByHarness`.

### Scenario fields

| Field | Meaning |
| --- | --- |
| `executable`, `args`, `cwd` | Program to start. Arguments are quoted MSVC-style. |
| `inheritEnv`, `env` | Environment for the child. |
| `size` `{columns, rows}` | Initial pseudo-console size. |
| `scrollback` | Scrollback limit of the screen model. |
| `replies` | `"none"` (default) answers no terminal queries. `"cursor"` answers DSR 5 and 6. |
| `inputEncoding` | `"auto"` (default) sends win32-input-mode records once the console requests DECSET 9001, and xterm bytes otherwise. `"vt"` and `"win32"` force one encoding. |
| `settle` `{quietMs, maxMs, unansweredMs}` | After each step, wait until output has been quiet for `quietMs` (default 400), or until `maxMs` (default 4000). While nothing was written since the step's last key, text, paste or raw input, the quiet lasts at least `unansweredMs` (default 0): a loaded machine can take longer than `quietMs` to answer. With `inputLog`, a file in which the program reports its input, a step also waits, up to 60 s, until the program has handled all it read, and `quietMs` counts from then on: the program appends a line `<pid> read <n> <units>` for each text of so many UTF-16 units it reads and `<pid> done <n>`, with the `n` of the last text it handled and further words that are not read here, once it has drawn the answer and waits for more input. An `n` of 18446744073709551615 says that another program takes the input: until the next line, only the output counts. While it has not read the step's input, or only a part of its `text`, the quiet lasts at least 10 s; so it does until the program has read a `resize`, which the console repaints before the program does. |
| `fastAfterExit` | `true` hurries once the program has exited: the `gapMs` after each key is skipped, and every settle, the cleanup's included, ends after at most 50 ms without output. Absent or `false` (default): the steps after an exit wait as the ones before it. |
| `observe` `{label: directory}` | Directories to scan before and after every step. |
| `copyChangedFilesUpTo` | Changed files up to this size are copied into the capture. |

### Step actions

Each step has exactly one action:

- `keys`: a list such as `["Ctrl+C"]` or `["Shift+Enter"]`, sent with `gapMs` between keys.
- `text`: typed text. Each UTF-16 unit is one key press.
- `paste`: pasted text. The `bracketed` option is `auto`, `always` or `never`; `auto` follows DECSET 2004. Line breaks become CR, as Windows Terminal sends them.
- `raw`: input bytes sent unchanged.
- `resize`: `{columns, rows}`.
- `post`: an `http://` URL on a loopback address. The harness sends an empty POST and records the response status, for example to release a mock provider's held events (`http://127.0.0.1:<port>/__mock/tick?n=1`). Other hosts are refused. While Windows has no socket buffer left (os error 10055), the harness sends the request again for up to five seconds.
- `sleepMs`
- `waitFor` (string or list) and `waitForGone`, matched against the visible text.
- `waitForInverse` waits for inverse video at the zero-based cell `[row, column]`.
- `waitForNotInverse` waits until the zero-based cell `[row, column]` is not drawn in inverse video, as when a selection shrinks.
- `waitForUnderlined` `{row, words}` waits until the underlined words of the last row that starts with the text `row` are exactly `words`.
- `waitForBackground` waits until the zero-based cell `[row, column, colour]` has that background, written as in the styled spans (`#373737`, or the index of a palette colour). An empty colour is the default background.
- `waitForTitleChange` waits until the terminal's title is another than when the step started: output that follows a frame without changing it.
- `waitForTitle` waits until the terminal's title contains the text, at once when it already does.
- `waitExit`
- `terminate`: an exit code. The step ends once the program has, after 60 s at most. With `whenRaw`, the harness first waits up to `timeoutMs` for output that arrives after the step starts and contains that text, even across chunks, then terminates at once. The step outcome records the chunk that completed the match, the time and raw offset of the termination, and whether a synchronized update (DECSET 2026) was still open then.
- `closeConsole` closes the pseudo console and waits up to 60 s for the program to end.
- `snapshot`

Each step also accepts these options:

- `label`
- `timeoutMs` (default 15000): how long a wait lasts at most. With `inputLog` it counts from when the program has handled the input it read, and the program gets 60 s for that.
- `again` `{keys, gapMs, everyMs}` or `{raw, everyMs}`, for a wait: while it is not met, this input is written every `everyMs` (default 1000, counted as `timeoutMs` is), for a key whose answer shows only for a moment; not while a program with an `inputLog` has yet to read the last input. When such a program handled the last `presses` inputs (default 1) within `withinMs` (default 400) of the first of them, on a machine whose processors were idle for at least `idlePercent` percent since (default 30), nothing is written again and the wait fails: the program missed what it was asked.
- `required`: if a required step fails, the run stops.
- `settle: false`
- `quietMs` and `maxMs`

## Output

| File | Contents |
| --- | --- |
| `raw.vt`, `chunks.jsonl` | Byte-exact output from the pseudo console, with arrival times. |
| `input.jsonl` | Every input write. |
| `steps.jsonl` | One record per step. |
| `timing.jsonl` | Where the run's time went: one line per step and a last one for the cleanup. See below. |
| `events.jsonl` | Mode changes, queries, OSC and DCS strings, title changes, kitty keyboard and modifyOtherKeys requests, and unhandled sequences, with byte offsets. |
| `files/NN/<label>/...` | Copies of changed files after step `NN`. |
| `result.json` | Exit status, the Unix time in milliseconds the `atMs` times count from (`startedAtUnixMs`), final screen, main-screen transcript (scrollback and grid), event counts, uninterpreted sequences, and the before/after listing of each observed directory. |

Each record in `steps.jsonl` contains:

- the cell grid of the active buffer, as text rows, styled spans and wide cells;
- the cursor position, visibility and pending wrap;
- a summary of modes, including alternate screen, bracketed paste, focus, mouse, win32-input, the kitty keyboard stack and modifyOtherKeys;
- title and bells;
- new scrollback lines;
- the byte range of raw output for the step;
- the events of the step;
- process state;
- filesystem changes.

The last two steps of every run are snapshots taken after the process exits and after the console is closed.

Each line of `timing.jsonl` but the last is `{"step": {...}, "snapshotMs": n}`, with times in milliseconds:

- `label`, and `kind`: the step's action, such as `keys` or `waitFor`;
- `beginMs`: when the step started, from the program's start;
- `actionMs`: how long its action took, key gaps, waits and sleeps included;
- `settleMs`: how long the settle after it took, and `settledBy`: `quiet`, `max`, `busy` (the program had not handled its input after 60 s) or `closed`, or `null` without a settle;
- `matched`: the outcome of a wait, or `null`;
- `nKeys`: the number of keys of a `keys` step, or `null`;
- `outputSinceMs`: when the last output arrived before the snapshot, from the program's start;
- `snapshotMs`: how long the snapshot took.

The last line is `{"cleanup": {"beginMs": n, "ms": n, "stillRunning": bool}}`: when the cleanup after the last step started, how long it took until the console's output ended, and whether the program was still running then.

Ryuzi's terminal tests (`apps/cli/tests/common/shell.rs`) run every launch with `settle` `{"quietMs": 150, "unansweredMs": 500}` and an `inputLog` and `fastAfterExit`. With `HARNESS_TIMING_DIR` set to a directory, they append one line per launch to `<dir>/<pid>.jsonl`, `<pid>` being the test process's: the test's arguments, its thread, the pid, the launch's number in the process, the milliseconds spent finding or building this tool (`toolMs`) and running it (`wallMs`), the console size, the first record of `chunks.jsonl` (`firstOutput`) and the lines of `timing.jsonl` (`steps`).

## Limits

- The screen model does not reflow on resize. It truncates or pads the grid and keeps the cursor row. After a resize, conhost repaints, and the app redraws on its own.
- The pseudo console is the inbox conhost. The conhost bundled with Windows Terminal could not be launched from here because access was denied. Its passthrough and input translation can differ from Windows Terminal's.
- With `replies: "none"`, queries such as `CSI >0q`, `CSI ?u` and `OSC 7501;?` stay unanswered.

Raw captures are evidence. They stay outside the repository, and fixtures refer to them only by evidence ID.
