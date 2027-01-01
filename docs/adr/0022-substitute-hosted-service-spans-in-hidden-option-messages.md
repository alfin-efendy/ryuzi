# 0022. Substitute hosted-service spans in hidden-option messages, and report hosted services unavailable

- Status: accepted
- Date: 2026-12-07
- Decided by: under owner delegation
- Kind: parity with identity substitution for the check messages; deliberate difference for using a vendor-hosted service.
- Deviates from reference: yes: a hosted-service use is reported unavailable
- Spec: f01/R9; f08/R46
- Amends: 0003
- Amended by: none
- Superseded by: none

## Context

The CLI arguments run's wave 4 fixture of [options hidden from help](../../tests/fixtures/cli/hidden-options.json) (evidence `7cf8e3d3-5d21-4767-90ae-5fc4da4da429`) records 11 check messages that name a vendor-hosted service: remote and cloud sessions, self-hosted environments, Remote Control, or the vendor's endpoints. Each exits 1 with empty stdout before any connection. `--remote` reports itself as `--cloud`, and `--pool` as `--environment`. [ADR 0003](0003-substitute-identity-in-root-help.md) covers `--cloud` and `--environment` in root help, and makes invoking them unavailable until a Ryuzi counterpart exists. The fixture keeps the comparator's wording for the other nine, with no recorded decision.

## Decision

ADR 0003's span-by-span substitution extends to these 11 messages. Every other word, the stream (stderr), the exit status and the profile effects stay as measured.

| Option, as measured | Comparator span | Ryuzi wording |
| --- | --- | --- |
| `--client-data-url <url>` | "the https://downloads.claude.ai/ address Anthropic gave you"; "Claude Code"; `CLAUDE_CODE_CLIENT_DATA_URL` | "the hosted configuration address you were given"; "Ryuzi" ([ADR 0001](0001-parity-contract.md)); `RYUZI_CLIENT_DATA_URL` ([ADR 0004](0004-own-profile-and-environment-namespace.md)) |
| `--sdk-url <url>` | "an approved Anthropic endpoint"; "Anthropic's backend" | "an approved hosted endpoint"; "the hosted backend" |
| `--attach-serve <session_id>` | "(cse_...)" | "(hosted session ID)" |
| `--pool <pool_id>`, reported as `--environment` | "(ccpool_...)" | "(hosted environment ID)", as in ADR 0003's `--environment` row |
| `--rc [name]` | "`claude remote-control`" | "`ryuzi remote-control`" (ADR 0001's executable) |
| `--remote`, reported as `--cloud`; `--forward-home-settings`; `--correlation-id`; `--metadata`; `--ref`; `--on-branch` | none: they name only options and "cloud session" | unchanged |

"Cloud session" and "Remote Control" stay, as they do in root help's `--cloud`, `--name` and `--remote-control` rows.

Hosted services are an accepted difference (F14):

- A hosted-service use is one that would contact the comparator's hosted service, because it passes every check above. For such a use, Ryuzi writes one line to stderr, nothing to stdout, sends no request and exits 1. The line is `Error: <option> is not available in Ryuzi.`, naming the option as the comparator's own messages do: `--remote` as `--cloud`, `--pool` as `--environment`.
- It applies to the 11 options above, and to root help's `--cloud`, `--environment`, `--teleport` and `--remote-control`.
- Malformed uses keep the comparator's parse-error behavior. A missing required value gives `error: option '<signature>' argument missing`, exit 1 and no entries, as measured. A value or combination that fails a check gives that check's message, with the substitutions above.

Rationale: a check message tells the user how a call is malformed, and that stays useful whatever the service, so it keeps parity once vendor names and ID prefixes are neutral. Ryuzi has no hosted session, environment or Remote Control service of its own. It cannot forward to the comparator's either without acting as another client ([ADR 0017](0017-live-proof-against-a-local-ollama-server.md)). One clear line says so, where silence or a connection error would mislead.

## Options not chosen

None recorded.

## Consequences

- This settles the message, stream and status that ADR 0003 left to F14 for `--cloud` and `--environment`.
- No hosted-service use was measured on the comparator: each needs the vendor's hosts or an account, and the probe rules allow neither. Which values pass each check is known from the check messages and static reading only. The CLI query work's clearance names the inputs it tests on each side of each check.
- The `hidden-options.json` notes that call these messages "not a settled contract" are restated by the CLI arguments run or the CLI query work when the CLI query work clears the hidden options.
- `--remote-control-session-name-prefix` only names sessions, and commands that name a hosted service, such as `ultrareview`, are outside this decision. Each is decided with its own entry.

## Evidence

Source: D20 in the wave 4 report.
