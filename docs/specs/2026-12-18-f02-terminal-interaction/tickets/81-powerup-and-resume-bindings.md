---
id: f02-terminal-interaction/81
type: story
title: "Use the bindings profile in the tour and resume lists"
status: ready-for-agent
blocked_by: []
covers: [R58]
areas: [input/list-profiles]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 81: Use the bindings profile in the tour and resume lists

## Outcome

Demo path: Change the Select navigation keys. Try them at the onboarding offer, in `/powerup` and in the resume list. Cancel a rename and a preview with different keys.

## Why

The onboarding offer and resume picker consult the default table. The lesson list matches keys directly. Spec: f02-terminal-interaction R58.

## Interfaces

Consumes (exists at this ticket's base):
- `keybindings::file::Profile`, the chord resolver, the accepted Workspace of `powerup-120x40.json` and the saved Sessions of the resume picker tests.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `list-bindings-120x40.json` first in fullscreen. Use a synthetic profile with Select Down unbound, Ctrl+N for `select:previous`, Ctrl+P for `select:next`, and Ctrl+K Ctrl+E for `select:accept`. Compare the default and edited profiles with Down, Ctrl+N, Ctrl+P, the chord and Esc. Try the step offer, its tour, `/powerup`, startup resume and `/resume`. Verify: record the file, focus, hints, accepted item and return screen per key. Include the rename, preview and interrupt trials below. Establish separately which screens use Select. Trace `Ts` for the offer and `E0o` for resume when a profile cannot reach a screen. Check the lesson list independently.
- [ ] AC2 Use the profile where AC1 shows it, including selection, cancellation, unbinding and chords. `chunk-b91r404j.js` `Ax` wraps children in `avt` by default and `Qe` loads the bindings. Compare the Select registration in `chunk-mj5w9p1s.js` `bt` and its list handler. Verify: compare each offer and list with AC1 and the unchanged default path. Check one local action per press and restore the caller’s focus after closing.
- [ ] AC3 On a saved Session open rename with Ctrl+R and preview with Space (`resume.rs` `choose_masked`). Move `confirm:no` to Ctrl+E in Settings and Ctrl+U in Confirmation and unbind Esc in each. Try Esc and both replacement keys in each view, then confirm preview with `confirm:yes` rebound to Ctrl+K Ctrl+E. Verify: compare rows, hints and chosen Session with AC1. Check the saved name at AS4. `chunk-a0n7jvjg.js` `E0o` uses Settings in rename, `dn` renders `bt` for the list and `Gn` uses Confirmation in preview.
- [ ] AC4 Move Global `app:interrupt` to Ctrl+Q and compare one press and a pair with Ctrl+C for startup and in-session resume. Verify: replay AC1 for the guide, exit status or return to the Session. Test cancellation at the 800 ms read-time boundary (`chunk-9s2a9ah9.js` `gFo`, ticket 68) and a live profile change followed by deletion.
- [ ] AC5 Run the shared terminal cases alongside the new comparisons. Verify: run the conhost targets `terminal_powerup`, `terminal_sessions`, `terminal_keybindings`, `terminal_composer`, `terminal_turn_keys`, `terminal_questions`, `terminal_selection`, `terminal_scrolling` and report the results.
- [ ] AC6 Update R58 in the ledger with the tests, any finding the recording disproved and the gaps still open. Keep other tickets’ gaps. Verify: regenerate the index and run `make docs-check`.

## Test seam

Use `terminal_powerup` and `terminal_sessions` with the profile setup of `terminal_keybindings`. Test focus and chord expiry at the input seam. Preserve the available lessons under D18.

Use the stock `tools/conpty-capture` harness for AS2 on conhost at 120x40 (ADRs 0001 and 0083). Save compact observations, build 2.1.337, evidence id, inputs and steps under `tests/fixtures/terminal/`. For unreachable cases, build from source and name the file, symbol and reason in `coverage`. If a recording disproves a finding, follow the recording, pin it with a test and report the difference. Stop for a decision only if source and recording disagree, two behaviours remain possible or an ADR must change.

## Scope

Owns: input/list-profiles.
Touches shared: `onboarding::offer_step`, `powerup::Panel::key` and `resume::choose_masked` at list, rename and preview input.
Out of scope: Question bindings, lesson content, Session storage changes and new shortcuts.

## Hints (may be stale)

`onboarding.rs` looks up Select on the default table. Its offer comment identifies `chunk-5evxgd5d.js` `Ts`. Trace its caller for any unreachable offer. `powerup.rs` matches arrows directly. `resume.rs` looks up Global and Confirmation before local editing. Use `tests/fixtures/sessions/resume-picker-and-continue-120x40.json` for the default list.

## Open questions

None.
