---
id: f02-terminal-interaction/19
type: story
title: "A first launch shows the theme picker and the other first-run screens"
status: ready-for-agent
blocked_by: [17]
covers: [R1, R73]
areas: [terminal/first-run]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: A first launch shows the theme picker and the other first-run screens

## Outcome

A first launch shows the theme picker first, then the API key dialog when an unapproved key is in the environment, the security notes and the trust dialog, in the same place on the screen. A relaunch in an accepted workspace opens on the composer frame with no first-run screen. `/powerup` teaches the product's features in short lessons, and `RYUZI_POWERUP_ONBOARDING` set to `banner` or `step` offers them. Demo path: Start in an empty profile and press Enter through the screens, then start again in the same workspace, then start with `RYUZI_POWERUP_ONBOARDING=step` and open `/powerup`, and compare each frame with its recording.

## Why

R1 is measured: Ryuzi shows no first-run screens (`apps/cli/tests/terminal_shell.rs::a_profile_without_onboarding_stays_unsupported` pins a profile without onboarding as unsupported), and no test compares the relaunch. The three recordings exist: `tests/fixtures/terminal/first-run-120x40.json`, `tests/fixtures/terminal/first-run-80x24.json` and `tests/fixtures/terminal/relaunch-trusted-workspace.json`. R73 is unmeasured, so this ticket records it first. The comparator's variable is `CLAUDE_CODE_POWERUP_ONBOARDING`, which Ryuzi reads as `RYUZI_POWERUP_ONBOARDING` and never as the `CLAUDE_CODE_` name (ADR 0004). A recording sets the comparator's name, and Ryuzi's test sets Ryuzi's name. Without the variable, the comparator asks a hosted flag whose default is off (`chunk-2r2g79xs.js`); Ryuzi has no hosted flag, so without the variable the offer stays off. Spec: f02-terminal-interaction R1, R73.

## Interfaces

Consumes (exists at this ticket's base):
- The seven built-in themes `auto`, `dark`, `light`, `dark-daltonized`, `light-daltonized`, `dark-ansi` and `light-ansi`, saved as the value of the key `theme` of the user settings file. (from 17)
- The theme picker of `/theme`, which previews the highlighted theme, saves it on Enter and restores the saved theme on Esc. (from 17)
- The API key dialog `api_key_dialog` (`apps/cli/src/adapters/input/tui/view.rs`) and the trust dialog (`view.rs`, heading ` Accessing workspace:`), both existing. The rows and answers of the trust dialog are F09's.
- The global state file `.ryuzi.json` in the profile, which the tests seed with `hasCompletedOnboarding: true` (`apps/cli/tests/common/shell.rs`, `seed_profile`).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `/powerup` and its onboarding offer are recorded as a fixture under `tests/fixtures/terminal/`, in the form of the existing fixtures, from a seeded profile (onboarding completed, the workspace trusted). Each launch records the rows and the drawn cursor of every step. The launches: (a) `/powerup` typed in the composer, then Down and Enter through every lesson until the list ends, then Esc, with the rows of each lesson and the files after exit; (b) `CLAUDE_CODE_POWERUP_ONBOARDING=banner`: the first frame, and the files after exit; (c) `CLAUDE_CODE_POWERUP_ONBOARDING=step`: the first frame, each key through the screens it shows, and the files after exit; (d) `CLAUDE_CODE_POWERUP_ONBOARDING=other` and the variable unset: the first frame, to show the offer stays off. Verify: manual: the fixture exists at 120x40, which is the only size the measuring harness gives; its `conditions` name the pinned build and the steps; the pull request names the recording steps and the build.
- [ ] AC2 Given the launches of `first-run-120x40.json`, `launches[0].steps`, when Ryuzi starts in an empty profile with the same keys and the dummy key `ANTHROPIC_API_KEY` set, then at each step its frame rows, buffer and drawn cursor equal the step's `expect` after the substitutions of ADR 0003 and the rows of AC4. The order is the theme picker, the API key dialog, the security notes, the trust dialog, then the composer. Each replaces the previous screen in place from the first row the previous one used, and the trust dialog erases everything the app drew before it. The Down and Up steps move only the focus, and the check mark stays on the current theme. Verify: a test at the AS2 seam at 120x40.
- [ ] AC3 Given the keys of `first-run-80x24.json`, then the rows of `expected.themePicker`, `apiKeyDialog`, `securityNotes`, `trustDialog`, `composer` and `exit` equal the fixture's at 80x24, with no welcome art and the 102-character workspace path broken after 78 characters in the trust dialog. Verify: a test at the AS2 seam at 80x24.
- [ ] AC4 The welcome art above the first-run screens is Ryuzi's own mark, 15 rows tall at 120x40 (rows 1 to 15) and absent at 80x24, because the product's art is an identity substitution (ADR 0003). The test compares its extent and the rows around it, and not its characters. The code-diff preview of the picker (rows 30 to 35 at 120x40, rows 15 to 20 at 80x24, between two dashed `╌` rules) is compared by its two rules and its row count here, and by its colours in ticket 17's test. Verify: a test at the AS2 seam at each size.
- [ ] AC5 Given each step of AC2, then the persistent files after it equal the step's `files` member under ADR 0015 and ADR 0004: after Enter on the theme picker, `settings.json` holds `"theme": "auto"`; after Enter on the security notes, `.ryuzi.json` holds `hasCompletedOnboarding: true` and `lastOnboardingVersion` with Ryuzi's version; after the trust answer, `.ryuzi.json` holds the workspace's trust record, as the F09 test of the trust dialog shows. The file `backups/.ryuzi.json.backup.{timestamp}` is added at the first write, as the comparator adds `backups/.claude.json.backup.{timestamp}`. The member `customApiKeyResponses.approved` of the fixture is not compared: Ryuzi stores no part of the key, not even to remember the answer (ADR 0010), and the test fails if any file holds the key, its first or last 20 characters or its last 8. Verify: a test at the AS4 seam through the profile after exit.
- [ ] AC6 Given a seeded profile and the accepted workspace, when Ryuzi starts, then the first frame, the frame 3 seconds later, the command menu after typing `/exit`, and the exit after submitting `/exit` equal `relaunch-trusted-workspace.json`, `expected.firstFrame`, `idleThreeSeconds`, `typeSlashExit` and `submitSlashExit`, with no first-run screen, no proxy connection and no Provider request. The timed rows of the footer (`timedEffects`) are compared in the composer tests and are not part of this criterion. Verify: a test at the AS2 seam at 120x40.
- [ ] AC7 Given the recordings of AC1, when Ryuzi is driven with the same keys and `RYUZI_POWERUP_ONBOARDING` under its Ryuzi name, then its rows, drawn cursor and files equal the fixture's, apart from the lessons' wording that names the product, which follows ADR 0003, and the features a lesson teaches, which are the ones Ryuzi has under the same names. Without the variable, or with another value, the first frame shows no offer. Verify: a test at the AS2 seam at 120x40.
- [ ] AC8 The ledger rows of R1 and R73 in `ledger.md` have the state `delivered` with the tests of AC2 to AC7 as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). The settings file, the global state file and the backups folder are also observed at AS4, through the profile after exit. The R1 fixtures are at 120x40 and 80x24. The new `/powerup` recording is at 120x40, because the measuring harness gives no other size.

## Edge cases to pin

- A launch with nothing listening at the configured proxy address goes on to the theme picker. The comparator's rows `Unable to connect to Anthropic services` and its exit 1 (`first-run-120x40.json`, `negativePaths`) have no Ryuzi counterpart (ADR 0021).
- Ctrl+C twice on the trust dialog exits 0 with the main screen empty and the cursor visible (`first-run-80x24.json`, `expected.exit`).
- The trust dialog's `Security guide` row has no link (ADR 0023).

## Scope

Owns: terminal/first-run.
Touches shared: the trust dialog and the API key dialog of F09 and F04, which this ticket only places in a sequence and does not change.
Out of scope: the trust dialog's rows and answers (F09), the settings dialogs (F09), the API key approval itself (ADR 0010), and the offline connection-failure path (ADR 0021).

## Hints (may be stale)

The comparator's first-run screens are in `chunk-98y7xn1b.js` and the theme picker in `chunk-k4y2synw.js`. Its onboarding offer is in `chunk-tjy9h1te.js`, where the onboarding is shown again when the variable is `banner` or `step` even after onboarding was completed. Its lesson and banner texts are in `chunk-2r2g79xs.js`.

## Open questions

None.
