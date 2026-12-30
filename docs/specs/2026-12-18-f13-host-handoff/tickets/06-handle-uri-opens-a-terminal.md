---
id: f13-host-handoff/06
type: story
title: "The handle-uri option opens a terminal in the link's folder"
status: ready-for-agent
blocked_by: []
covers: [R6]
areas: [deep-link/launch]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: The handle-uri option opens a terminal in the link's folder

## Outcome

`--handle-uri <uri>` parses a deep link and opens a terminal program in the link's folder, running a Session that gets the link's prompt as a launch argument to fill in, not to send. Demo path: run `ryuzi --handle-uri <link>` with a stub terminal program on `PATH` and read what the stub received.

## Why

Nothing records a deep link launch, its Windows terminal choice or its errors, and Ryuzi has no `--handle-uri`. Spec: f13-host-handoff R6.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- The hidden options `--deep-link-origin`, `--deep-link-repo`, `--deep-link-last-fetch`, `--deep-link-cwd-b64` and `--prefill-b64`, which the root parser accepts and ignores (existing, `apps/cli/src/adapters/input/cli/hidden.rs`).

Produces (exact, because 05 and 07 build on it):
- `--handle-uri <uri>` on the command line, which calls `launch_from_link`.
- `launch_from_link(link) -> Result<(), LinkError>`, which opens the terminal program with the arguments of the launched Session.
- `DEEP_LINK_SCHEME`, the text of Ryuzi's own link scheme. The builder chooses it under ADR 0001 and product-parity/D1, and it is never `claude-cli`.

## Acceptance criteria

- [ ] AC1 The reference's `--handle-uri` is recorded as fixtures through the harness (print mode, on loopback), for every error of AC4, AC5 and AC6, with the exit status and standard error of each. The reference's own scheme appears in those messages, and Ryuzi's tests use `DEEP_LINK_SCHEME` in its place. The argument shapes of a successful launch (AC2 and AC3) are recorded as a static reading of chunk-x2q84p4s.js (functions `E`, `u`, `q` and `h`), because the harness opens no visible window (rule 6 of its task header) and has no stub program that records the arguments it is started with. Verify: manual: the fixtures exist, and the pull request names the recording steps, the static reading and the reference build used.
- [ ] AC2 Given `<scheme>://open?cwd=<folder>&q=<prompt>` with an absolute `cwd` and a `PATH` that holds a stub `wt.exe`, when `--handle-uri` runs, then the stub is started with the folder as its working folder and the arguments `-d <folder> -- <Ryuzi's executable> --deep-link-origin --deep-link-cwd-b64=<folder as base64url> --prefill-b64=<prompt as base64url>`, in that order, with every `;` in the folder and in the executable's path written as `\;`. The status is 0, nothing is written to standard output or standard error, and the mock Provider gets no request. Verify: a test at AS1 reads the stub's arguments and folder.
- [ ] AC3 Given the four terminal programs in turn, when `--handle-uri` runs, then the first of `wt.exe`, `pwsh.exe` and `powershell.exe` found on `PATH` is used, and with none of them the Command Prompt is used (the program named by `ComSpec`, else `<SystemRoot>\System32\cmd.exe`). Windows Terminal gets the arguments of AC2. PowerShell gets `-NoExit -Command "& '<executable>' <launch arguments>"`, with `"` removed from the executable and `'` doubled. The Command Prompt gets `/d /v:off /s /k "<executable> <launch arguments>"` verbatim, with each part in double quotes, tabs and line feeds turned into spaces, `"` and `%` removed and trailing backslashes doubled. The terminal is started detached, with no standard streams, and with a visible window. Verify: a test at AS1 with stubs on `PATH`, in each of the four cases, compares the stub's arguments with the static reading of AC1.
- [ ] AC4 Given a link that cannot be used, when `--handle-uri` runs, then standard error holds `Deep link error: <message>` and the status is 1. The messages, with Ryuzi's scheme, are: `Invalid deep link: expected <scheme>:// scheme, got "<link>"` (a link that starts with `<scheme>:` without `//` is accepted); `Invalid deep link URL: "<link>"`; `Unknown deep link action: "<action>"` for an action other than `open` and `install-plugin`; `Invalid repo in deep link: expected "owner/repo", got "<repo>"`; `Deep link query contains disallowed control characters` (a line feed and a tab are allowed); `Deep link query exceeds 5000 characters (got <n>)`; the cwd errors of chunk-by2mydwv.js (`Invalid cwd in deep link: ...` for a UNC or network path, a `..` segment, a relative path, a path through a network link, and `Deep link cwd contains disallowed control characters`, `... invisible or bidirectional control characters` and `... exceeds 4096 characters`); and, for an `open` link whose prompt holds `/plugin`, `/plugins` or `/marketplace`, then `install` or `i`, then a word that does not start with `-` and holds a `/` or a `:` (the pattern is case-insensitive), `A link can't fill in /plugin install with a git address. Type it yourself.`. No terminal is started. Verify: a test at AS1 compares standard error and the status with the AC1 fixtures for each message.
- [ ] AC5 Given `--handle-uri <uri>` followed by any further argument, when it runs, then standard error holds two lines, and the status is 1. The first is `ryuzi: rejected deep-link invocation — unexpected arguments after the URI.` The second runs from `The OS protocol handler passes exactly` to `place other flags before it.`, as in chunk-80cvw2cq.js. Verify: a test at AS1 compares standard error and the status with the AC1 fixture, with `ryuzi` for the reference's `claude` (ADR 0003).
- [ ] AC6 Given no terminal program that can start (none of the three on `PATH`, and `ComSpec` naming a file that does not exist), when `--handle-uri` runs, then the start is tried again without the working folder, and when that fails too, standard error holds `Couldn't open a terminal. Make sure a supported terminal app is installed.`, the status is 1 and no Session is created. A start that raises an error instead gives `Deep link error: <message>` and the status 1. Verify: a test at AS1 compares standard error, the status and the absence of a Session with the AC1 fixture.
- [ ] AC7 Given `<scheme>://open?repo=Owner/Name` with no `cwd`, and Ryuzi's global state file holding `githubRepoPaths` with the key `owner/name` (lower case) and a list of folders, when `--handle-uri` runs, then the folder is the first listed folder that exists, `--deep-link-repo=Owner/Name` and `--deep-link-last-fetch=<ms>` follow `--deep-link-origin` (the last fetch is the later modification time of `FETCH_HEAD` in the clone's git folder and in its common git folder, and the option is left out when neither exists), and the working folder is passed in `--deep-link-cwd-b64`. With no such folder, the folder is the user's home folder and neither repo option is passed. With neither `cwd` nor `repo`, the folder is the home folder. Verify: a test at AS1 with a stub on `PATH` and a clone folder made by the test.
- [ ] AC8 The ledger row of R6 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes, an isolated profile and a stub terminal program on `PATH`, observed through the stub's arguments, standard error and the exit status.

## Edge cases to pin

- A prompt with CRLF line breaks reaches the launch argument with LF breaks (chunk-by2mydwv.js, `del`).
- An `open` link with no `q` passes no `--prefill-b64`.
- `--handle-uri` as the last argument, with no link after it, is not handled here: the root parser sees it, as it does today.

## Scope

Owns: deep-link/launch.
Touches shared: the root parser (the option is found in argv before the parser runs, as the reference does).
Out of scope: the registration (05), what the launched Session does with its launch options (07), the draft the link fills (F02, f02/R51), an `install-plugin` link (its parse and the `/plugin install` text it builds have no row in the F13 or F10 spec yet, so this ticket builds nothing for it), and the update of `githubRepoPaths`, which the reference makes when a Session starts in a GitHub repository (no spec row owns it; AC7 only reads the key).

## Hints (may be stale)

The reference's code is in chunk-sk23fbq3.js (`Bji`), chunk-80cvw2cq.js (`vCs`), chunk-x2q84p4s.js (`se`, `y`, `E`, `u`) and chunk-by2mydwv.js (`z3d`, `lel`, `del`).

## Open questions

None.
