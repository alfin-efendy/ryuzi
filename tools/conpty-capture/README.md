# conpty-capture

`conpty-capture` is the shared Windows pseudo-console harness for terminal characterization (C02). It runs a program unchanged under a fixed-size ConPTY, drives it with scripted input, and records what a terminal would show after each step. It runs the comparator and a Ryuzi binary with the same scenario file.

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
| `settle` `{quietMs, maxMs}` | After each step, wait until output has been quiet for `quietMs` (default 400), or until `maxMs` (default 4000). |
| `observe` `{label: directory}` | Directories to scan before and after every step. |
| `copyChangedFilesUpTo` | Changed files up to this size are copied into the capture. |

### Step actions

Each step has exactly one action:

- `keys`: a list such as `["Ctrl+C"]` or `["Shift+Enter"]`, sent with `gapMs` between keys.
- `text`: typed text. Each UTF-16 unit is one key press.
- `paste`: pasted text. The `bracketed` option is `auto`, `always` or `never`; `auto` follows DECSET 2004. Line breaks become CR, as Windows Terminal sends them.
- `raw`: input bytes sent unchanged.
- `resize`: `{columns, rows}`.
- `post`: an `http://` URL on a loopback address. The harness sends an empty POST and records the response status, for example to release a mock provider's held events (`http://127.0.0.1:<port>/__mock/tick?n=1`). Other hosts are refused.
- `sleepMs`
- `waitFor` (string or list) and `waitForGone`, matched against the visible text.
- `waitExit`
- `terminate`: an exit code. With `whenRaw`, the harness first waits up to `timeoutMs` for output that arrives after the step starts and contains that text, even across chunks, then terminates at once. The step outcome records the chunk that completed the match, the time and raw offset of the termination, and whether a synchronized update (DECSET 2026) was still open then.
- `closeConsole`
- `snapshot`

Each step also accepts these options:

- `label`
- `timeoutMs` (default 15000)
- `required`: if a required step fails, the run stops.
- `settle: false`
- `quietMs` and `maxMs`

## Output

| File | Contents |
| --- | --- |
| `raw.vt`, `chunks.jsonl` | Byte-exact output from the pseudo console, with arrival times. |
| `input.jsonl` | Every input write. |
| `steps.jsonl` | One record per step. |
| `events.jsonl` | Mode changes, queries, OSC and DCS strings, title changes, kitty keyboard and modifyOtherKeys requests, and unhandled sequences, with byte offsets. |
| `files/NN/<label>/...` | Copies of changed files after step `NN`. |
| `result.json` | Exit status, final screen, main-screen transcript (scrollback and grid), event counts, uninterpreted sequences, and the before/after listing of each observed directory. |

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

## Limits

- The screen model does not reflow on resize. It truncates or pads the grid and keeps the cursor row. After a resize, conhost repaints, and the app redraws on its own.
- The pseudo console is the inbox conhost. The conhost bundled with Windows Terminal could not be launched from here because access was denied. Its passthrough and input translation can differ from Windows Terminal's.
- With `replies: "none"`, queries such as `CSI >0q`, `CSI ?u` and `OSC 7501;?` stay unanswered.

Raw captures are evidence. They stay outside the repository, and fixtures refer to them only by evidence ID.
