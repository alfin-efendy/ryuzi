---
id: f13-host-handoff/07
type: story
title: "A Session launched from a deep link takes the four launch options"
status: ready-for-agent
blocked_by: [06]
covers: [R7]
areas: [deep-link/launch-options]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: A Session launched from a deep link takes the four launch options

## Outcome

`--deep-link-origin`, `--deep-link-repo`, `--deep-link-last-fetch` and `--deep-link-cwd-b64` change the launched Session as the reference's do: the Session opens in the link's folder and shows what the link supplied. Demo path: start a Session with each option and compare what it shows with the recording.

## Why

Nothing records what the four options change in the launched Session, and Ryuzi lists them as hidden options without an effect. Spec: f13-host-handoff R7.

## Interfaces

Consumes (exists at this ticket's base):
- `launch_from_link(link) -> Result<(), LinkError>` (from 06)
- The start of an interactive Session with a draft that a launch option can fill (the `--prefill` draft of f02-terminal-interaction/08, a ticket of another spec: no edge crosses specs, so the orchestrator builds that ticket first)

Produces (exact, because no ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's Session with the four options is recorded as fixtures through the harness, with `tools/conpty-capture` as the terminal and the mock Provider: with `--deep-link-origin` alone; with it and `--deep-link-repo`; with it, `--deep-link-repo` and `--deep-link-last-fetch` (a recent time, an old time and no time); with it and `--deep-link-cwd-b64` (a valid folder and an invalid value); with it and `--prefill-b64` (a short text, a text of more than 1000 characters and an invalid value); with `--prefill-b64` and no `--deep-link-origin`; and with a link prompt that starts with `/`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `--deep-link-origin`, when an interactive Session starts, then it shows the launch warning whose first line is `This session was opened by an external deep link in <folder>`, with the Session's working folder in `<folder>` and the home folder written as `~`. Verify: a test at AS2 compares the screen with the AC1 fixture.
- [ ] AC3 Given `--deep-link-origin` and `--deep-link-repo <slug>`, then the warning has a second line `Resolved <slug> from local clones · last fetched <time>`. `<time>` is the age of `--deep-link-last-fetch <ms>` (milliseconds since the epoch) in the words of the recording, or `never` when the option is absent. When the option is absent or older than 7 days (604,800,000 ms), the line ends with ` — AGENTS.md may be stale` (the reference says `CLAUDE.md`, ADR 0003 and ADR 0026). With no `--deep-link-repo`, the line is absent. Verify: a test at AS2 compares the screen with the AC1 fixtures for the recent, the old and the absent time.
- [ ] AC4 Given `--deep-link-origin` and `--deep-link-cwd-b64 <value>` holding a base64url folder, then the Session's working folder is that folder when the folder is an absolute path (a drive letter and a separator) of at most 4096 characters, with no UNC or network path, no `..` segment, no control character, no invisible or bidirectional control character, and no route through a network link. For any other value, or a value that is not base64url, the option is ignored: the Session opens in the launch folder, and only the debug log (F01) names the reason. Verify: a test at AS2 compares the screen with the AC1 fixtures for the valid and the invalid values, and a unit test of the folder rules.
- [ ] AC5 Given `--deep-link-origin` and `--prefill-b64 <value>` and no `--prefill`, then the base64url text, with CRLF turned into LF, is put in the draft without being submitted, and the warning gains a line: `The prompt below was supplied by the link — review carefully before pressing Enter.` for a text of up to 1000 characters, and `The prompt below (<n> chars) was supplied by the link — scroll to review the entire prompt before pressing Enter.` for a longer one, with `<n>` written as the recording shows. A text that holds a control character other than a line feed or a tab, is longer than 5000 characters or is not base64url is ignored, and no request is sent before Enter. Verify: a test at AS2 compares the screen with the AC1 fixtures and reads the mock Provider's log.
- [ ] AC6 Given no `--deep-link-origin`, when a Session starts with `--deep-link-repo`, `--deep-link-last-fetch`, `--deep-link-cwd-b64` and `--prefill-b64`, then none of them changes the Session, the draft stays empty and the launch warning is not shown. Verify: a test at AS2 compares the screen with the AC1 fixture.
- [ ] AC7 Given a link opened with `--handle-uri` and a stub terminal program, when the stub's arguments are started as Ryuzi, then the Session opens in the link's folder with the launch warning and the link's prompt in the draft. Verify: a test at AS1 and AS2 that reads the stub's arguments from 06 and starts the executable with them.
- [ ] AC8 The ledger row of R7 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec (argv, pipes, an isolated profile and a stub terminal program on `PATH`) for the arguments, and the terminal program at AS2 on conhost (ADR 0001) for the screen and the working folder.

## Edge cases to pin

- A link prompt that starts with `/` is tracked by the reference (`slashLinesUnderLinkWarning` of chunk-5b915d1r.js). The AC1 fixture decides what that changes on the screen, and the builder follows it.
- With `--deep-link-origin` the reference shows the launch warning in place of the pre-filled notice of F02 (chunk-sk23fbq3.js, `Vt`).

## Scope

Owns: deep-link/launch-options.
Touches shared: the hidden options of the root parser (four entries, parsed by f01/R9) and the start of the interactive Session.
Out of scope: the launch itself (06), the registration (05), the notice of `--prefill` without a link (F02, f02/R51) and the telemetry the reference sends for a deep link (hosted, not copied).

## Hints (may be stale)

The reference's code is in chunk-8wnzpmd9.js (`qYi`), chunk-sk23fbq3.js (`Vt`), chunk-0vwcd928.js (`iOl`, `aOl`) and chunk-by2mydwv.js (`lel`, `del`).

## Open questions

None.
