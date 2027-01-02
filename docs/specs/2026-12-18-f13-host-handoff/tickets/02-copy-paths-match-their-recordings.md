---
id: f13-host-handoff/02
type: story
title: "A copy takes the reference's paths and names them in its notice"
status: ready-for-agent
blocked_by: []
covers: [R3]
areas: [clipboard/copy-paths]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: A copy takes the reference's paths and names them in its notice

## Outcome

Any copy writes to the native clipboard, the tmux buffer inside tmux, an OSC 52 sequence and a temporary file as the reference does, and its notice names the path the reference reports. Demo path: choose the clipboard in the `/export` dialog in a plain conhost terminal, once with the environment unchanged and once with `SSH_CONNECTION` set, and compare the notice and the bytes the terminal receives with the recording. `/copy` itself comes with 03.

## Why

`tests/fixtures/terminal/copy-paths-120x40.json` records the order of the copy paths, the OSC 52 bytes, the temporary file and the notices of 2.1.358. Ryuzi writes only the Windows clipboard. Spec: f13-host-handoff R3.

## Interfaces

Consumes (exists at this ticket's base):
- The Windows clipboard writer `copy_to_clipboard` of the export dialog and the sign-in screen (existing, `crates/ryuzi-engine/src/adapters/output/process.rs`).
- The export dialog's clipboard choice (existing, `apps/cli/src/adapters/input/tui/export.rs`).

Produces (exact, because 03 and 04 build on it):
- `copy_text(text, file_name) -> CopyNotice`, the copy path of `/copy` and its picker: the clipboard step, then the temporary file, then the notice.
- `CopyNotice` holds the notice text, the clipboard path (`native`, `tmux`, `osc52` or `none`) and the temporary file's path when one was written.
- `write_copy_file(text, file_name) -> io::Result<PathBuf>`, which writes the temporary file alone, for the picker's `w` key.

The clipboard step alone (the clipboard paths, with no file) is the part the export dialog calls.

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/terminal/copy-paths-120x40.json holds `/copy` and the `/export` clipboard choice unchanged, with `SSH_CONNECTION`, with `TMUX`, with `STY`, with a failing `tmux`, in VS Code and with a file that cannot be written, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given `SSH_CONNECTION` set and neither `TMUX` nor `STY`, when the clipboard step runs, then the terminal receives `ESC ] 52 ; c ;`, the base64 of the UTF-8 text and `BEL`, the Windows clipboard is untouched, and the `/export` notice reads `Conversation sent to your terminal's clipboard · if paste fails, /export to a file`. Verify: a test at AS2 through the export dialog compares the bytes and the notice with the AC1 fixture.
- [ ] AC3 Given no `SSH_CONNECTION`, when the clipboard step runs, then the Windows clipboard holds the text, the same OSC 52 sequence as in AC2 is written to the terminal as well, and the `/export` notice reads `Conversation copied to clipboard`. The test puts a marker text on the clipboard first, reads the clipboard back through the Windows clipboard API (the `clipboard-win` crate, already a dependency of the engine), and restores the marker text afterwards. Verify: a test at AS2 through the export dialog compares the bytes and the notice with the fixture and reads the clipboard.
- [ ] AC4 Given `TMUX` set, when the clipboard step runs, then the program `tmux` is started with `load-buffer -w -` and the text on its standard input, is started again with `load-buffer -` when the first start exits with a non-zero status (copy-tmux-w-fails), and the program writes the OSC 52 sequence followed by the same sequence wrapped as `ESC P tmux ;` with every `ESC` doubled and closed by `ESC \`. Given `STY` set and `TMUX` unset, then it writes `ESC P ESC ] 52 ; c ;`, the base64 cut into pieces of 76 characters joined by `ESC \ ESC P`, `BEL` and `ESC \`. With `SSH_CONNECTION` also set, the notice names the tmux buffer for `TMUX` and OSC 52 for `STY`. Without `SSH_CONNECTION` the notice names the native clipboard, because the reference picks the native clipboard first on Windows outside SSH, but the load and the wrapping still happen. The inbox conhost does not pass these wrappers on whole, so the terminal of the test receives what the fixture's `terminalReceives` holds: no closing `ESC \` after the tmux wrapper, and for `STY` only the first piece of 76 characters (copy-sty-long). Verify: a test at AS2 through the export dialog, with a stub `tmux` program on `PATH` that records its arguments and standard input, compares the bytes, the arguments and the notice with the fixture, and a unit test compares the bytes that the program writes with the wrapping above.
- [ ] AC5 Given any of the clipboard paths, when `copy_text` runs, then the file is written to the Ryuzi temporary folder (ADR 0019), holds the text in UTF-8, and the notice has two lines. The first line is the path label with its first letter capitalised and `(<n> characters, <m> lines)`: `Copied to clipboard`, `Copied to tmux buffer`, `Sent to your terminal's clipboard`, or `Not copied to clipboard` for `none`. The second line is the lead of the path and the file's path: `Also written to` for native, `Paste with prefix + ], or use` for tmux, `If paste fails, use` for OSC 52 and `Written to` for `none`. `<n>` counts UTF-16 code units, `<m>` counts line feeds plus one, and a count of 1 is singular (`1 character`, `1 line`). Verify: a unit test of `copy_text` against the AC1 fixtures, with the path normalised.
- [ ] AC6 Given a file written by `copy_text` or `write_copy_file`, when the program exits, then the file is gone and at most an empty `ryuzi/` is left in the temporary folder (ADR 0019). Verify: a test of the writer's cleanup that lists the temporary root before and after.
- [ ] AC7 Given no temporary root (none of `RYUZI_TMPDIR`, `TEMP`, `TMP`, `SystemRoot` and `windir` is set, ADR 0019 and ADR 0033), when `copy_text` runs, then the clipboard step still happens, no file is written, the notice has its first line only, and nothing is written to standard error. This follows the reference, which keeps the first line when its file write fails (chunk-sh96k28f.js, function `C`). Verify: a unit test of `copy_text` with the environment cleared.
- [ ] AC8 Given the export dialog's clipboard choice, when it copies, then it uses the clipboard step of AC2 to AC4 and writes no file. Its notice is `Conversation ` followed by the label of the path in lower case (`copied to clipboard`, `copied to tmux buffer`, `sent to your terminal's clipboard`, `not copied to clipboard`) and the suffix of the path: nothing for native, ` · paste with prefix + ]` for tmux, ` · if paste fails, /export to a file` for OSC 52 and ` · /export to a file instead` for none, as chunk-6wm56x2x.js has it and the AC1 fixtures record. Verify: a test at AS2 on the export dialog compares the notice with the fixture and finds no file in the temporary folder.
- [ ] AC9 The ledger row of R3 has the new tests as proof. Its state and gap say that the Windows paths are built and that the macOS and WSL native writes wait for the further platforms phase (product-parity/D16). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal program at AS2 of the root spec on conhost (ADR 0001): the screen, the bytes written to the terminal (`raw.vt` of `tools/conpty-capture`) and the Windows clipboard, seeded with a marker text and restored. The temporary file is compared through the notice, not on disk (ADR 0015); the unit tests of AC5 to AC7 read it in Ryuzi's own temporary folder.

## Edge cases to pin

- A text with characters outside ASCII is base64-encoded as UTF-8 in the OSC 52 sequence (copy-ssh).
- With `TMUX` set and no `tmux` program, the notice still names the tmux buffer (copy-tmux-absent).
- The reference leaves its file in the temporary folder after the exit. AC6 keeps the rule of ADR 0019.
- `none` is the reference's result when it withholds its OSC 52 sequence for a VTE terminal older than 0.53 (`VTE_VERSION` below 5300, chunk-g2fmx5fx.js). It cannot occur on Windows with a real console, so a unit test covers it. With `VTE_VERSION` 5200 the reference still sends the sequence on Windows (copy-vte-old).
- In the terminal of VS Code 1.123 and 1.124 (`TERM_PROGRAM` `vscode`, `TERM_PROGRAM_VERSION` from 1.123.0 up to but not including 1.125.0), a text with characters outside ASCII gets a line between the two lines of the notice: `⚠ VS Code 1.123/1.124 will mojibake this paste — update to ≥1.125; the file below is unaffected`, or the same without the words after the semicolon when no file was written (chunk-g2fmx5fx.js, `Xsn`; chunk-sh96k28f.js, `C`). A unit test of `copy_text` covers both, and one with an ASCII text finds no such line (copy-vscode, copy-nofile-vscode, copy-vscode-ascii, copy-vscode-125).

## Scope

Owns: clipboard/copy-paths.
Touches shared: the export dialog's clipboard choice (F06, f06/R19), which calls the clipboard step, and the temporary folder (ADR 0019, ADR 0031, ADR 0033).
Out of scope: the selection copy and `copyOnSelect` (F02, f02/R22), the Linux clipboard tools (08), the macOS `pbcopy` and WSL `powershell.exe` writes (further platforms phase, product-parity/D16), and the `/connect` sign-in screen's copy of its address, which keeps its direct clipboard call.

## Hints (may be stale)

The reference's code is in chunk-g2fmx5fx.js (`dG`, `ct`, `b0e`, `H4`), chunk-fkfff33e.js (`vUt` and the label table) and chunk-sh96k28f.js (`C` and `G`).

## Open questions

None.
