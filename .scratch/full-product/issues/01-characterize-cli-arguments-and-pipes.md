# C01: Characterize CLI arguments and pipes

ID: C01

Status: ready-for-agent

Milestone: M0

Families: F01

Seams: S1

Requires gates: D0

Predecessors: none

Clearance: characterization only

Integrated: pending

Blocked by: [D0 approval](../../../plans/README.md).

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
| [`-p` with prompt on stdin](../../../fixtures/print/stdin-text.json) | Print, text; dummy key, loopback mock | `Mock reply.` and LF on stdout; empty stderr; exit 0. One streamed `POST /v1/messages?beta=true` with the default model; the prompt, trailing LF included, is the last user text block. A session file is written; temp keeps an fswatch probe | Workspace untouched | `fdef4348-05f2-46b4-84e3-861e587dbbe3` |
| [`-p "<prompt>" --output-format json`](../../../fixtures/print/json-result.json) | Print, JSON; dummy key, loopback mock | One compact JSON object and LF; 26 top-level keys in fixed order. `session_id` matches the request session header and session file; IDs and timings are normalized | Cost and model usage depend on the comparator's built-in catalog (undecided) | `941e26f3-f92b-48ec-8f3f-5d94698d1496` |
| [`-p --output-format nope`](../../../fixtures/print/invalid-output-format.json), [`-p --input-format nope`](../../../fixtures/print/invalid-input-format.json) | Print; mock running | `error: option '<flags>' argument 'nope' is invalid. Allowed choices are …` on stderr, exit 1; no Provider request, no entries | — | `5a4fc77e-455b-409b-bac1-1e55d55e12df` |

Probe isolation: the comparator collects `.claude` rules, skills, commands and agents from every directory above the workspace. It stops only at the home directory named by the environment. Print-mode probes therefore used the workspace's parent as the home directory and set `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1`. A first attempt without both read instruction and skill files above the probe root; those captures were deleted. The [loopback mock](../../../tools/mock-provider/README.md) records each request.

Static reading only, not measured: `-V` alone and `--version --verbose` also take the version fast path (the latter adds a commit line). A near-miss long option adds a `(Did you mean …?)` line. On a terminal, help wraps to the terminal width. Whitespace-only stdin gets a different `-p` error.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
