---
id: f13-host-handoff/04
type: story
title: "The copy command offers a picker of code blocks and quotes"
status: ready-for-agent
blocked_by: [03]
covers: [R2]
areas: [clipboard/copy-picker]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: The copy command offers a picker of code blocks and quotes

## Outcome

When a reply holds code blocks or quotes, `/copy` opens the reference's picker, and `copyFullResponse` skips it. Demo path: run `/copy` on a reply with two code blocks, pick one, then choose "Always copy full response" and run `/copy` again.

## Why

Nothing records the picker or `copyFullResponse`, and Ryuzi has neither. Spec: f13-host-handoff R2.

## Interfaces

Consumes (exists at this ticket's base):
- `/copy [N]` copies the Nth latest assistant reply, the latest when N is absent (from 03)
- `copy_text(text, file_name) -> CopyNotice` (from 02)
- `write_copy_file(text, file_name) -> io::Result<PathBuf>` (from 02)

Produces (exact, because no ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's picker is recorded as fixtures through the harness, with `tools/conpty-capture` as the terminal and the mock Provider, for a reply with a code block of a named language, a code block with no language, a quote, and two quotes next to each other. The fixtures hold the rows, the keys (Enter on each kind of row, `w`, Esc), the choice "Always copy full response", and `/copy` with `copyFullResponse` set in the profile's global configuration. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a reply with code blocks or quotes, when the user runs `/copy`, then a picker titled `Copy response` lists `Full response` with `<n> chars` and `<m> lines` as its meta, then one row for each code block and quote, then `Always copy full response` with the description `Skip this picker in the future (revert via /config)`. A block row is labelled with the first line that is not blank, cut to 120 characters with `…`, or `(code block)` when there is none. Its meta is the language, or `quote`, and `<k> lines` when the block has more than one line. Adjacent quotes make one row, and an empty quote makes none. Verify: a test at AS2 compares the screen with the fixture.
- [ ] AC3 Given the picker, when the user presses Enter on a row, then that part is copied through `copy_text`, with the file name `response.md` for the full response, `copy.md` for a quote and `copy` plus the language for a code block (`copy.ts` for `ts`, with every character that is not a letter or a digit removed from the language, and `copy.txt` for no language or `plaintext`), and the screen shows the notice of 02. Verify: a test at AS2 reads the clipboard, which the test seeded with a marker text and restores afterwards, and compares the screen with the fixture.
- [ ] AC4 Given the picker, when the user presses `w` on a row, then that part is written to the temporary file through `write_copy_file` without touching the clipboard, and the screen shows `Written to <path>`. When the write fails, the screen shows `Couldn't write the file: <message>`. Verify: a test at AS2 reads the clipboard and compares the screen with the fixture, and a unit test of the failure text with an unwritable temporary root.
- [ ] AC5 Given the picker, when the user presses Esc, then the screen shows `Copy cancelled` and nothing is copied or written. Verify: a test at AS2 reads the clipboard.
- [ ] AC6 Given the choice "Always copy full response", when it is made, then `copyFullResponse` is set to `true` in Ryuzi's global state file (`~/.ryuzi.json`, ADR 0004) unless it already is, the full response is copied, and the screen shows the notice of 02 followed by the line `/copy now skips this picker. Change it in /config`. Verify: a test at AS2 reads the clipboard, the file and the screen.
- [ ] AC7 Given `copyFullResponse` set to `true`, or a reply with no code block and no quote, when the user runs `/copy`, then the full response is copied with no picker and the screen shows the notice of 02. Verify: a test at AS2 for both cases.
- [ ] AC8 The ledger row of R2 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal program at AS2 of the root spec on conhost (ADR 0001): the screen, the keys and the Windows clipboard, seeded with a marker text and restored, against the mock Provider.

## Edge cases to pin

- The reference offers one more `w` key, with the hint `write full response to file`, only while a state holds that `Qe()` of chunk-jejvrp4j.js reads (chunk-sh96k28f.js, the picker's `keys`). The AC1 fixtures decide when the hint shows.

## Scope

Owns: clipboard/copy-picker.
Touches shared: Ryuzi's global state file (one key, `copyFullResponse`).
Out of scope: the copy paths (02), the messages of `/copy` for a Session with no reply or a bad N (03), and the `Skip the /copy picker` toggle in the `/config` panel (F09, which owns `/config`).

## Open questions

None.
