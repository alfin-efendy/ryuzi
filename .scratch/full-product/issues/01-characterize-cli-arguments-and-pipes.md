# C01: Characterize CLI arguments and pipes

ID: C01

Status: ready-for-agent

Milestone: M0

Families: F01

Seams: S1

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: 284630449fd9c4086bc951845389045381d7f1d5 for the wave 1 and wave 2 entries below. Later entries: pending.

Blocked by: none. [D0](../../../plans/README.md) is Approved.

## Measurement

Invoke a CLI option without its required value; expand to positional inputs, aliases, help and pipe/format combinations.

- [x] [Missing model value](../../../fixtures/cli/missing-model-value.json) is characterized twice in separate fresh profiles with piped EOF.
- [x] [Root help](../../../fixtures/cli/root-help.json) and [root version](../../../fixtures/cli/root-version.json) each repeat byte-for-byte at piped EOF. Neither left entries in the observed workspace, profile or temporary directories. Help advertises public signatures; their effects are separate cases.
- [ ] Characterize the remaining entries, recording both output channels, status and EOF behavior.
- [ ] For each entry, record invocation, mode, preconditions, observable result, negative path and an opaque evidence ID or a specific blocker. Keep raw captures and pins external. A measured reference is not an implementation.

### Wave 1: root queries and single print results

Each case ran twice against the pinned comparator, in separate fresh profiles, with stdin, stdout and stderr piped and stdin at EOF. Both runs agreed after the listed normalizations. Raw captures stay outside the repository under the evidence IDs.

- [x] `--help` alone: full text
- [x] `-h` and `-v` alone
- [x] Precedence of `--version` with `--help` or an operand
- [x] Unknown option and a second missing value
- [x] `-p` with no input
- [x] `-p` with the prompt on stdin, text output
- [x] `-p "<prompt>" --output-format json`
- [x] `-p` with an invalid `--output-format` or `--input-format`

| Invocation | Mode and preconditions | Observable result | Negative path | Evidence |
| --- | --- | --- | --- | --- |
| [`--help`](../../../fixtures/cli/root-help.json) | Piped; no key | 315 LF-terminated lines on stdout, re-wrapped at 80 columns by the recorded layout. Empty stderr, exit 0, no directory entries. Expected text applies the ADR 0001 substitutions; 11 identity spans stay undecided (`fixtures/cli/root-help.json` `identity.undecided`). | Undecided rows are not a settled contract | `3be02ccd-81d6-4a71-aa9c-6aceecd8ce86` (supersedes `c44c2a5b-…`, whose raw capture is not retained) |
| [`-h`](../../../fixtures/cli/short-help.json), [`-v`](../../../fixtures/cli/short-version.json) | Piped; no key | Byte-identical to `--help` and `--version` captured alongside them; empty stderr, exit 0, no entries | — | `263188fe-90bf-448f-89c0-190858808ef8` |
| [`--version --help`](../../../fixtures/cli/version-then-help.json), [`--help --version`](../../../fixtures/cli/help-then-version.json), [`--version extra`](../../../fixtures/cli/version-extra-operand.json) | Piped; no key | The version line on stdout in all three; no help text, empty stderr, exit 0, no entries | An operand after `--version` is not rejected. Ryuzi's P01 stub currently exits 1 for it; matching this is outside P01's recorded clearance | `6449bdbe-b08c-43c2-b4a1-b2e8c65f4cf2` |
| [`--no-such-option`](../../../fixtures/cli/unknown-option.json), [`--output-format`](../../../fixtures/cli/missing-output-format-value.json) | Piped; no key | `error: unknown option '--no-such-option'` or `error: option '--output-format <format>' argument missing`, one LF, stderr only; exit 1; no entries | Same format and status as `--model` | `67e9d317-ddf4-4adf-87e6-4b86f3869949` |
| [`-p`](../../../fixtures/print/no-input.json) | Print; empty stdin; dummy key, loopback mock | `Error: Input must be provided either through stdin or as a prompt argument when using --print` on stderr, exit 1, no Provider request. The profile is initialized first (global config, backup, `sessions/`; `claude/` under temp) | Workspace untouched | `bac1d182-ce17-4e97-9c55-465ba185fc8f` |
| [`-p` with prompt on stdin](../../../fixtures/print/stdin-text.json) | Print, text; dummy key, loopback mock | `Mock reply.` and LF on stdout; empty stderr; exit 0. One streamed `POST /v1/messages?beta=true` with the default model; the prompt, trailing LF included, is the last user text block. A session file is written; temp keeps an fswatch probe | Workspace untouched | `49ef0bae-0f9a-4af0-8f80-5f9c2b6bdd75` (supersedes `fdef4348-…`, whose mock log lowercased header names) |
| [`-p "<prompt>" --output-format json`](../../../fixtures/print/json-result.json) | Print, JSON; dummy key, loopback mock | One compact JSON object and LF; 26 top-level keys in fixed order. `session_id` matches the request session header and session file; IDs and timings are normalized | Cost and model usage depend on the comparator's built-in catalog (undecided) | `4bbb8509-d3d0-4291-8ccb-4461aa699fe5` (supersedes `941e26f3-…`, whose mock log lowercased header names) |
| [`-p --output-format nope`](../../../fixtures/print/invalid-output-format.json), [`-p --input-format nope`](../../../fixtures/print/invalid-input-format.json) | Print; mock running | `error: option '<flags>' argument 'nope' is invalid. Allowed choices are …` on stderr, exit 1; no Provider request, no entries | — | `5a4fc77e-455b-409b-bac1-1e55d55e12df` |

Probe isolation: the comparator collects `.claude` rules, skills, commands and agents from every directory above the workspace. It stops only at the home directory named by the environment. Print-mode probes therefore used the workspace's parent as the home directory and set `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1`. A first attempt without both read instruction and skill files above the probe root; those captures were deleted. The [loopback mock](../../../tools/mock-provider/README.md) records each request, keeping header names in the case they were sent. The comparator capitalizes 16 of the 21 request header names and sends 5 in lowercase.

Evidence refresh: the raw captures behind the earlier [missing model value](../../../fixtures/cli/missing-model-value.json) and [root version](../../../fixtures/cli/root-version.json) fixtures (`179601f6-…`, `58d91749-…`) were not retained. Both cases were run again twice in fresh profiles, with the home directory as the workspace's parent. They matched the recorded bytes and status and left no entries. They now cite `4b14113c-2242-473a-9601-da529b02e88e` and `a2d21697-6df4-4918-8d8f-30151ee0dffe`.

### Wave 2: early-closed readers, terminal help and the wave-1 static readings

Each case ran twice against the pinned comparator, in separate fresh profiles in fresh directories outside the account's home directory. No directory from the workspace up to the drive root held `.claude`, `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.git`. Each run's home was the workspace's parent and also held the profile, app data and temporary directories. The environment was built from scratch. Piped cases started suspended in a job object, so every process that joined the job was counted, and the process shared the harness's console. Terminal cases used [conpty-capture](../../../tools/conpty-capture/README.md) on conhost. Both runs agreed in every case. The raw captures and the probe scripts stay outside the repository under the evidence IDs; none contains the account name or real-profile content.

A condition check (`4eafa4eb-ff2d-4863-ad2f-acaf84de12bf`, 115 runs) repeated the piped cases with the stdout pipe's buffer and the console arrangement varied. Every run gave the same bytes, status and entries as the fixture it repeats. The process count is 1 when the process shares the harness's console or has none (`DETACHED_PROCESS`). It is 2 when the process gets a console of its own (`CREATE_NEW_CONSOLE` or `CREATE_NO_WINDOW`), because the console host, `conhost.exe`, joins the job; the comparator starts no process of its own. The early-close result was observed with the default pipe buffer, 4096 bytes, which is smaller than the help. With a 65536-byte buffer, which holds the whole help, the process had exited before a reader that held the pipe for 1.5 s closed it. In six interleaved rounds, every version fast-path run exited before every `--verbose --version` run. Times are not compared beyond the order and bound each fixture states.

- [x] `--help` with a reader that closes after the first bytes
- [x] `--version` with a reader closed before the first write
- [x] `--help` on a terminal at 80x24
- [x] `--help` on a terminal at 120x40
- [x] `-V` alone
- [x] `--version --verbose`
- [x] A near-miss long option, including two spellings equally close to two options
- [x] `-p` with whitespace-only input

| Invocation | Mode and preconditions | Observable result | Negative path | Evidence |
| --- | --- | --- | --- | --- |
| [`--help`, reader closes early](../../../fixtures/cli/help-reader-closes-early.json) | Piped, with the default 4096-byte pipe buffer, smaller than the help; stdin at EOF; the reader makes one read of at most 64 bytes and then closes; no key | The reader gets the first 64 bytes of the help. The rest of the help is still in the pipe and the process is still running when the reader closes. It exits after the close, within 1 s, with status 0. Empty stderr, one process and none left, no entries | Holding the pipe open for 1.5 s before closing it gives the same result. So does closing the read end before the start, which delivers nothing. With a 65536-byte buffer the process has already exited when a reader that held the pipe for 1.5 s closes it, with the same status and streams. The wave-1 report found that Ryuzi panics with exit 101 instead | `6fd30254-10a1-4379-85de-cc27262114b1`; condition check `4eafa4eb-ff2d-4863-ad2f-acaf84de12bf` |
| [`--version`, reader closed before the first write](../../../fixtures/cli/version-reader-closed.json) | Piped; stdin at EOF; the read end of stdout is closed before the process is created; no key | Nothing delivered, empty stderr, exit 0, one process and none left, no entries | — | `1a09f5e0-4183-433a-9240-f45a81f691e8` |
| [`--help` on a terminal, 80x24](../../../fixtures/terminal/help-80x24.json) | All three streams on the pseudo console; scrollback 5000; no key | Same 80-column layout as piped. The main screen holds 316 rows, because the terminal wraps the 117-cell `--json-schema` example line and no other. Exit 0, cursor visible on the blank row after the text, no styles, no entries. The application sets no mode or title and sends no query. The rows holding root help's 11 undecided identity spans depend on open decision D1 and are not a settled contract until it is decided | The only mode and title events (9001, 1004, the executable path as title) come from the pseudo console; a `cmd /d /c ver` control shows the same events | `e48a6579-74c9-4634-ae09-c200593a872d` |
| [`--help` on a terminal, 120x40](../../../fixtures/terminal/help-120x40.json) | As above, at 120x40 | Help follows the terminal width: descriptions wrap at 80 cells instead of 40, giving 183 lines instead of 315. Every row keeps its form, and no line is wider than 120 cells, so the terminal wraps none. Re-rendering the measured rows with the recorded layout rule at 120 columns reproduced both transcripts. Exit 0; same modes and effects as at 80x24. The same D1 rows are not a settled contract | Below 70 columns every described row would stand alone (static reading) | `31efa9e1-0d7b-47c8-aa5a-55a5962af1d3` |
| [`-V`](../../../fixtures/cli/short-capital-version.json) | Piped; stdin at EOF; no key | Byte-identical to `--version`; empty stderr, exit 0, no entries. Static reading says it takes the version fast path; every measured run exited before every run the full parser answered | — | `0d745d8c-c6fd-4545-8d4a-69911b5b1986`; condition check `4eafa4eb-ff2d-4863-ad2f-acaf84de12bf` |
| [`--version --verbose`](../../../fixtures/cli/version-verbose.json) | Piped; stdin at EOF; no key | The version line, then `Commit: ` and the 40-character build commit, each with LF; empty stderr, exit 0, no entries. The version line follows [root version](../../../fixtures/cli/root-version.json). The commit line is undecided: no recorded decision (ADR 0001 or D1–D9) says whether or how a Ryuzi build records its commit, so it needs an owner decision and is not a settled contract. `-v --verbose` and `-V --verbose` give the same bytes | `--verbose --version` goes through the full parser (static reading) and prints only the version line; each of its runs exited after every fast-path run | `60d126b3-1be2-4278-9ece-0ad47a5d5af8`; condition check `4eafa4eb-ff2d-4863-ad2f-acaf84de12bf` |
| [Near-miss long option](../../../fixtures/cli/near-miss-option.json) | Piped; stdin at EOF; no key | On stderr, `error: unknown option '--verison'` and then `(Did you mean --version?)`, both LF-terminated; exit 1, no entries. `--modle x` suggests `--model`. Ties list every candidate: `--bame` gives `(Did you mean one of --bare, --name?)` and `--fide` gives `(Did you mean one of --file, --ide?)` | `-x` gets no suggestion line | `fab77811-668f-442c-a232-ac019b426cca` |
| [`-p` with whitespace-only input](../../../fixtures/print/whitespace-only-input.json) | Print; stdin holds spaces, tabs and CRLF; dummy key, loopback mock | `Error: Input contained only whitespace. Provide a prompt with text through stdin or as a prompt argument when using --print` on stderr, exit 1, no Provider request. Stream, status and profile and temp effects match [no input](../../../fixtures/print/no-input.json); only the message differs | A whitespace-only prompt argument with empty stdin gets the same message | `b3341f5d-a5e7-40e6-b8ef-816a1531c1a7` |

Proxy address: `HTTPS_PROXY` and `HTTP_PROXY` pointed at `127.0.0.1:9`, but another process on the machine listened there during these runs, so the address was not dead and connections to it were not observed. The CLI cases exit in the argument parser or the version fast path, and the print case made no Provider request. In the condition check, sampling the TCP table every few milliseconds found no connection owned by the process in any run.

Static reading, not measured: help below 70 columns; the version output of a build that records no commit (no commit line); Unicode whitespace other than spaces, tabs and CRLF in print input; which spelling of an option with two long names is a suggestion candidate; and the console input mode left after help on a terminal. When stdin and stdout are terminals, the bundle puts stdin in raw mode for early keystroke capture, and the pseudo console does not show that mode.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-06, integration under owner delegation: `w2/tip` (`1a6c29d`) was merged into `main` with `--no-ff` as `284630449fd9c4086bc951845389045381d7f1d5`, without conflict. On that commit the root crate and both tools pass `cargo fmt --check`, Clippy with `-D warnings` and their tests.
  - Integrated: the wave 1 and wave 2 entries above, with their 23 fixtures (15 under `fixtures/cli/`, the 6 print fixtures named in the tables, and [help-80x24](../../../fixtures/terminal/help-80x24.json) and [help-120x40](../../../fixtures/terminal/help-120x40.json)), and the [mock provider](../../../tools/mock-provider/README.md).
  - These record the comparator's behavior; they are not a Ryuzi delivery. The wave 1 fix `186fa34` had no second verification pass (wave 1 report, finding 1); the wave 2 entries were reproduced by an independent verifier (`250fea6a-…`).
  - Still open: the unchecked Measurement items and the static readings listed above.
