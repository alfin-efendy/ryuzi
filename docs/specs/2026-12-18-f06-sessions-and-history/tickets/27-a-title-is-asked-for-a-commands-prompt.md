---
id: f06-sessions-and-history/27
type: story
title: "A title is asked for a command's prompt and kept at an exit"
status: ready-for-agent
blocked_by: []
covers: [R16]
areas: [sessions/title-requests]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 27: A title is asked for a command's prompt and kept at an exit

## Outcome

A Session that starts with a prompt command gets a title, and a title that arrives while a Turn runs survives an exit during that Turn. Demo path: run a project command as the first prompt, see its title on the tab, and press Ctrl+C twice before the Turn ends; the picker shows the title.

## Why

Three differences stand in the ledger row of R16, and no other open ticket holds them. Spec: f06-sessions-and-history R16.

- A prompt command sends no title request and ends no asking. The reference asks with the command's name and description (`tests/fixtures/terminal/title-cadence-120x40.json`, case `command`: the request's text is `/greet`, a line end and `Greets the team warmly`).
- A title that arrives during a Turn is recorded at the Turn's end. The reference writes it on arrival (chunk-7efwbsvy.js, `_runImpl`), so an exit during the Turn loses it in Ryuzi only.
- A refused title request goes once. The reference repeats it at once without a beta header (the same recording, case `error-titled`).

## Interfaces

Consumes (exists at this ticket's base):
- The title requests and their rules, `TitleRequests`, and the `ai-title` record (existing).
- A prompt command's name and description (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a shell launch whose first prompt is a project command with a description, when it is sent, then one title request goes out whose session text is the command's name, a line end and the description, the reply's title is on the tab, and the next plain prompt asks for none. Verify: a test at the shell seam compares the case `command` of `tests/fixtures/terminal/title-cadence-120x40.json`.
- [ ] AC2 Given a title that arrives while the Turn's reply is held, when the shell is left before the Turn ends, then the journal holds the title once, after the last whole record, and the picker shows it. Verify: a test at the shell seam holds the reply and reads the journal and the picker of the next launch.
- [ ] AC3 Given a title request that is refused with status 400, when the Turn goes on, then no second request with the same body goes out, and the next prompt asks again as recorded. The reference's repeat only drops a beta header, which Ryuzi does not send, so a repeat would be the same request. Verify: a test at the shell seam counts the title requests of the case `error-titled`.
- [ ] AC4 Given the new tests, when the ledger is updated, then the row of R16 in `ledger.md` has the state `delivered` with them as proof, and its text says why a refused request is not repeated. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid, the terminal title and the Session journal out, against the mock Provider, which answers the title request and the main request apart.

## Edge cases to pin

- A command without a description sends its name alone.
- The journal has one writer. A title written during a Turn goes through that Turn's recorder, between two of its records.
- The words of the title's prompt are Ryuzi's own (ADR 0025). Since 2.1.345 the reference asks for a title that names the goal of the work, and Ryuzi's prompt may ask for the same.

## Scope

Owns: sessions/title-requests.
Touches shared: the command expansion (F03) and the Turn's recorder.
Out of scope: names that the user gives (09), a name that the picker does not find (26) and the terminal title variable (F02).

## Open questions

None.
