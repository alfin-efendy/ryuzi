# 0041. Ask in plan mode with the measured prompts, and approve a plan without auto mode

- Status: accepted
- Date: 2026-12-09
- Decided by: under owner delegation, as an owner ruling
- Kind: parity, with identity substitution and [ADR 0004](0004-own-profile-and-environment-namespace.md)'s directory, for the plan-mode prompt, the plan dialog's other choices, the plan file and the ctrl+g row. Deliberate difference for the base-URL notice and the auto-mode choice.
- Deviates from reference: yes: no base-URL notice and no auto-mode choice
- Spec: f08/R26; product-parity/D21
- Amends: 0025
- Amended by: 0025
- Superseded by: none

## Context

Source: D39 in the wave 8 report. It refines the plan-mode bullet of [ADR 0025](0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md) for interactive mode.

ADR 0025 has Ryuzi omit the comparator's hosted check and auto mode. In plan mode, a call that the comparator would send to that check "continues through the rest of the permission flow, as in `default`". The action-authorization characterization's [interactive plan mode](../../tests/fixtures/authorization/plan-mode-120x40.json) (evidence `85e761b8-bd4b-4941-b62a-578777670ad7`; transcript check `c74c42d1-ddf2-4097-a995-d4951d8f037e`; timed rows `fb9dd0eb-9b39-4911-a299-35482a1b2a4f`) records what the comparator does when the check cannot run, as with a loopback base URL:

- **The notice and the ask.** It draws a five-row notice in the transcript. The notice says that auto mode can't check actions because the requests go through `127.0.0.1:{mockPort}`, and that whoever runs that address must pass the server-side check through to use auto mode, with a link. It then falls back to a two-choice prompt: the tool rows, the command between dashed rules, ` Auto mode can't check actions in this session, so this one needs your approval`, ` Do you want to proceed?`, ` ❯ No` and `   Yes` with the focus on No, and ` Esc to cancel · Tab to amend`. Yes runs the call in plan mode, and No or Esc denies it.
- **"Ready to code?"** ExitPlanMode with a plan file opens this dialog. It shows the plan file rendered and three choices: `1. Yes, and use auto mode`, `2. Yes, manually approve edits` and `3. Tell Claude what to change`, an input row with `shift+tab to approve with this feedback`. Its last row is `ctrl+g to edit in Notepad · ~\profile\plans\plan-the-marker-{planWords}.md`. Choice 2 approves the plan and switches to default mode. Choice 3 with text rejects the plan, and plan mode goes on. Without a plan file the dialog is `Exit plan mode?`, with `1. Yes, and switch to default (ask each time) for this session` and `2. No`.
- **The plan file** is `{profile}\plans\<slug>-<words>.md`. The slug comes from the first prompt (`plan-the-marker` for `Plan the marker.`), and the random words were two in each of the six runs that wrote one. The transcript names the file in a `plan_mode` attachment, and the approval's `tool_result` names it too.

## Decision

**The ask: parity.** With auto unavailable, a Bash call and a Write in the working folder use the measured default prompts when the Session starts in plan mode, and a new Write in that folder after entering plan mode through the composer offers `1. Yes` and `2. No` only. Other calls after cycling are being measured. The prompt's rows and reasons follow the measured cases with [ADR 0003](0003-substitute-identity-in-root-help.md)'s identity substitution. In print mode ADR 0025's rule stands: such a call is denied as needing approval.

**No base-URL notice: deliberate difference.** Ryuzi does not draw the transcript notice that names the base URL and explains how to get auto mode through it. Ryuzi offers no hosted auto mode (ADR 0025), so there is nothing for that notice to explain, and its advice could not work.

**"Ready to code?": the comparator's choices without auto mode.** The dialog offers the comparator's choices in its order, without `Yes, and use auto mode` (deliberate difference). That leaves `Yes, manually approve edits` and then `Tell Claude what to change`, numbered from 1 in that order. Each does what it does in the comparator. The first approves, sends the comparator's approval `tool_result` and system text, and switches to default mode. The second rejects with the typed feedback and keeps plan mode. `Exit plan mode?` without a plan file is parity. The owner edit of 2026-12-12 under Consequences supersedes this paragraph's choices; its sentence on `Exit plan mode?` stands.

**The plan file: parity, in Ryuzi's profile.** It lives in `plans\` under Ryuzi's profile directory (`~/.ryuzi`, or `RYUZI_CONFIG_DIR`; ADR 0004), where the comparator keeps it under its own. It is named by the comparator's rule: a slug of the first prompt, then random words (the owner edit of 2026-12-12 under Consequences gives the rule's shape and the word lists). The dialog row, the transcript attachment and the approval texts name that path.

**The ctrl+g row: parity.** The row names the editor that the draft-editing ticket's editor rules name: `VISUAL`, then `EDITOR`, trimmed, with the comparator's IDE names, else Notepad ([editor name](../../tests/fixtures/terminal/editor-name-hint-120x40.json), [IDE editor names](../../tests/fixtures/terminal/editor-ide-name-hint-120x40.json); the editor paste and tui clearance of the draft-editing ticket, the editor ide names clearance of the draft-editing ticket). ctrl+g opens that editor on the plan file.

Texts that name the comparator's assistant, such as `Here is Claude's plan:`, `Approved Claude's plan`, `Rejected Claude's plan`, `Claude wants to exit plan mode` and `Tell Claude what to change`, name Ryuzi (ADR 0003, ADR 0025). The approval `tool_result` and the `## Exited Plan Mode` system text are short functional messages, which ADR 0025 keeps with identity spans substituted. The plan-mode instructions are prose sent to the Provider, so Ryuzi writes its own.

Rationale: the measured prompts for a Session without auto mode give the approval choices for Ryuzi's case. The base-URL notice and the auto-mode choice both lead to a hosted service that Ryuzi cannot reach without acting as another client ([ADR 0017](0017-live-proof-against-a-local-ollama-server.md)). Dropping only those keeps the rest of the dialog, its order and its keys as users of the comparator know them. A plan file in Ryuzi's own profile keeps Ryuzi's data out of the comparator's directory (ADR 0001).

### 2026-12-17 — EnterPlanMode

The Model can ask to enter plan mode with `EnterPlanMode`, a deferred tool like `ExitPlanMode` (`plan-mode-120x40.json`). Only the person at the shell can agree. A rule, a hook or a permission mode cannot grant entry. Print mode neither offers the tool nor enters plan mode through it. For a call in the main Session, the shell's current mode alone tells whether the Session is already in plan mode. If it is, the call succeeds without a question or a change of mode.

The question opens with Yes in focus.

```text
 Enter plan mode?
 Ryuzi explores the code and writes a plan. No code changes until you approve it.

 In plan mode, you are still asked about every action that you would otherwise be asked about.

 ❯ Yes, enter plan mode
   No
```

The shell changes mode at Yes and records the change as it does for Shift+Tab. An interruption before or after the answer follows the ordinary rules of a Turn. Before Yes the call changes nothing. After Yes an interruption leaves the successful result in place, even if it comes before the next reply.

The call has no row of its own. Live and on replay, a successful call leaves these two rows.

```text
● Entered plan mode
  ⎿  Ryuzi is exploring and planning an approach.
```

No or Esc leaves `● Declined to enter plan mode`. When the journal cannot distinguish an interruption before the answer from a No, both the live transcript and replay show that same row. A distinguishable interruption, including a later call cancelled in the same reply, leaves `● Interrupted while entering plan mode`.

## Options not chosen

None recorded.

## Consequences

- ADR 0025's plan-mode bullet reads with this decision for interactive mode. Its rules for print mode, the `safeguards` member and auto mode are unchanged.
- The Action-approval ticket clears interactive plan mode against `plan-mode-120x40.json` under this decision. Its masks are the notice rows, the auto-mode choice and what follows choice 1, which Ryuzi cannot reach.
- Not measured: ctrl+g, Shift+Tab in the dialog, a plan file written by the Write tool, a read-only action in plan mode and a plan longer than the screen (the fixture's coverage). Each needs a fixture before an implementation clears it.
- By static reading, when auto mode is unavailable the comparator's dialog puts `Yes, auto-accept edits` where `Yes, and use auto mode` stands (`modules/chunk-7efwbsvy.js` builds the choices, and `modules/chunk-kjvk014p.js` holds the labels). That branch was not measured, so it is not this decision's contract (ADR 0025: static readings are not a contract). The action-authorization characterization is asked to measure it, and a later ruling may adopt it.
- The register's plan-mode row points here.
- Owner edit, 2026-12-12, under delegation: D53 in the wave 9 report settles the branch without auto mode that the static-reading bullet above leaves to a later ruling, and the plan file's words. The action-authorization characterization measured both in wave 9: [the plan dialog without auto mode](../../tests/fixtures/authorization/plan-dialog-no-auto-120x40.json) (evidence `b8fe8784-28b5-4b13-abf6-81ead79bac70`) and [ctrl+g, plan file names and read-only actions](../../tests/fixtures/authorization/plan-ctrlg-and-names-120x40.json) (`b8fe8784-28b5-4b13-abf6-81ead79bac70`; timed rows `160c3d92-ad30-4263-ae28-7be3fed728a0`).
  - **"Ready to code?": parity.** The dialog is the comparator's dialog without auto mode, as the first fixture records it. This replaces the two-choice paragraph above.
    - `1. Yes, auto-accept edits` approves the plan into acceptEdits, with the footer `⏵⏵ accept edits on (shift+tab to cycle)`.
    - `2. Yes, manually approve edits` approves it into default, with the footer `⏸ manual mode on`.
    - `3. Tell Ryuzi what to change` rejects it with the typed feedback and keeps plan mode.
    - Shift+Tab approves into acceptEdits and sends the text typed on choice 3 as feedback. The fixture measures it with the focus on choice 1 or 2, and on choice 3 with text typed.
    - The first focus, on choice 1, and the footers after each choice are the fixture's. `Exit plan mode?` without a plan file stays parity.
    - Rationale: a Ryuzi Session is always in the state that fixture measures, so its dialog is the comparator's behavior for Ryuzi's case. A dialog that no comparator state shows has no contract.
  - **The auto-mode notice: deliberate difference.** Where the comparator then draws `auto mode disabled by settings` (row 35 after choice 2), Ryuzi draws nothing. ADR 0025 has no auto-mode notice, and Ryuzi has no auto mode for a setting to disable.
  - **Plan file names: parity in shape, Ryuzi's own words.** Names keep the shape that the second fixture measures. The slug rule takes the first prompt's first four words, lowercased, with each run of characters other than `a`–`z` and `0`–`9` replaced by `-`, cut to 40 characters, with dashes trimmed at both ends; then `-{adjective}-{noun}` follows. With no slug, the name is `{adjective}-{verb}-{noun}`. When a name is taken, at most ten names are tried and the last is kept; the count of ten comes from the fixture's static reading, and its runs show a taken name reused.
    - The words come from Ryuzi's own project-owned lists, written for Ryuzi and of a size similar to the comparator's (219 adjectives and 409 nouns in this build) ([CONTRIBUTING](../../CONTRIBUTING.md), ADR 0025, [ADR 0046](0046-keep-the-comparators-extension-vocabulary-under-ryuzis-names.md)). They never come from the comparator's bundled lists.
    - The fixtures mask the words, so nothing compared changes.
- Owner edit, 2026-12-14, under delegation: [the dialog without auto mode](../../tests/fixtures/authorization/plan-dialog-no-auto-120x40.json), [its outcomes](../../tests/fixtures/authorization/plan-dialog-no-auto-outcomes-120x40.json) and [interactive plan mode](../../tests/fixtures/authorization/plan-mode-120x40.json) settle the measured dialog cases. ADR 0025 records the composer's cycle notice and footer.
  - The dialog opens focused on choice 1. Choice 1 approves into `acceptEdits`, and choice 2 approves into `default`. Shift+Tab from any choice approves into `acceptEdits`, even with an empty choice 3, and appends any typed feedback after the `tool_result` in the same message. With explicit bypass consent and `bypassPermissions` available, choice 1 and Shift+Tab approve into `bypassPermissions`.
  - Enter on choice 3 with text rejects the plan, sends the feedback at once and stays in plan mode. The revised plan opens with focus on choice 1. Enter on an empty choice 3 or Esc rejects the plan and stops the Turn in plan mode. The next prompt carries the rejection and interruption. Without a plan file, `Exit plan mode?` uses Yes to exit to `default` and No or Esc to stay in plan mode.
  - Approval sends the correlated `tool_result` followed by `## Exited Plan Mode`, with the decision records in the fixtures. Choice 1 and Shift+Tab carry `shownPlanDigest`, the lowercase hexadecimal SHA-256 of the plan text sent with ExitPlanMode. Choice 2 and Yes without a plan file omit the digest.
  - Writes to the Session's plan file run without a prompt. The outcomes fixture's `w10-e4-ask` records the default Bash and Write questions when the Session starts in plan mode. The default mode and cycle clearance of the Action-approval ticket, `narrowed.planMode`, records the numbered Yes and No for the new Write after cycling into plan mode.

## Evidence

The fixtures and evidence ids this decision rests on are cited in Context, Decision and Consequences.
