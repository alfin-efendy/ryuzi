---
id: f12-background-and-delegated-work/35
type: story
title: "--proactivity sets how much the Session acts alone"
status: ready-for-agent
blocked_by: [33, 34]
covers: [R75]
areas: [proactivity]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 35: --proactivity sets how much the Session acts alone

## Outcome

Demo path: compare the first main request for --proactivity ask, default and proactive with the baseline and with the gate disabled.

## Why

The open work of R75. Spec: f12-background-and-delegated-work R75.

## Interfaces

Consumes (exists at this ticket's base):
- `CronCreate` (from 33). The text that tells the level also tells which of four tools the Session offers (AskUserQuestion, EnterPlanMode, ScheduleWakeup and CronCreate), so it can match the recording only when the last two exist.
- `ScheduleWakeup` (from 34), the other of those two tools.
- `--proactivity <level>` as a hidden root option that Ryuzi accepts and does not use (existing, `apps/cli/src/adapters/input/cli/hidden.rs`, `tests/fixtures/cli/hidden-options.json`).
Produces (exact, because no other ticket builds on it):
- `--proactivity <level>`: a hidden root option with the choices `ask`, `default` and `proactive`.

## Acceptance criteria

- [ ] AC1 Record --proactivity ask and a plain control in `proactivity-print.json`. Compare whether and where an attachment appears. When present check its level, the availability of AskUserQuestion, EnterPlanMode, ScheduleWakeup and CronCreate, and the continued limits of plan mode, permission mode and destructive actions. Verify: AS3 request comparison by facts. `chunk-ht86dyvc.js` hides help through Bze. In `chunk-ck34z4n7.js` Bze returns false while BW separately checks attachment eligibility and S1i (`chunk-1fxgzmkf.js` reads the host selector gate). In `chunk-apeq4vjx.js` Mpt consults BW before emitting an active attachment.
- [ ] AC2 Given print mode with `--proactivity default` and with no `--proactivity` and no variable, then the request carries what the recording shows for each: the added text, or none. Verify: an AS3 test against the same recording as AC1.
- [ ] AC3 Given `--proactivity proactive` alone, then the request carries what the recording shows. Given `RYUZI_PROACTIVE` set to a true value, with and without `--proactivity proactive`, and given `RYUZI_DISABLE_PROACTIVITY` set to a true value with `--proactivity ask` and with `--proactivity proactive`, then each request carries what the recording shows for that case. Verify: an AS3 test against the same recording as AC1, which sets the reference's `CLAUDE_CODE_PROACTIVE` and `CLAUDE_CODE_DISABLE_PROACTIVITY` (ADR 0004: Ryuzi reads only the `RYUZI_` names, and a recording sets the reference's names).
- [ ] AC4 Given --proactivity bogus, compare stderr, exit status, choice order and absence of requests with the invalid case of AC1. Verify: AS1 argument test. Keep the missing-value guard at `hidden-options.json` options[46].alone and root help unchanged.
- [ ] AC5 If no offline case adds text, implement the measured parsing and choices only and report that result. Keep R75 partial with the attachment gap. Otherwise cite 35 and any remaining gaps. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

Record AC1–4 together as separate print cases. Check choice order against R4e and default against djt in chunk-apeq4vjx.js. Do not infer activation from help visibility.

The family spec's Testing decisions: an AS3 test with the mock Provider (the requests), and an AS1 test with argv for the invalid choice. The option's name, its choices and the error texts match the recording word for word. The added text is compared by the facts it carries (ADR 0025, ADR 0079).

## Edge cases to pin

- `--proactivity` is still absent from root help (`tests/fixtures/cli/root-help.json`), because the reference's switch that shows it is off.
- `--proactivity` with no value still gives `error: option '--proactivity <level>' argument missing` (`tests/fixtures/cli/hidden-options.json`). The existing test guards it.

## Scope

Owns: proactivity, and the state and proof of the ledger row of R75.
Touches shared: the hidden-option parser (one option gains its choices).
Out of scope: changing the level during a Session (the `set_proactivity_level` control request is F11's, the keys are F02's), the text that withdraws a level, and scheduled work (33, 34).

## Hints (may be stale)

- The reference's levels are `["ask","default","proactive"]` and the default is `default` (`chunk-apeq4vjx.js`). The added text is a `proactivity` attachment there, and `proactive` also needs the proactivity gate to be on (`chunk-ck34z4n7.js`), so compare `CLAUDE_CODE_PROACTIVE` both set and unset.
- Record only through the measurement harness (print mode, on loopback; its rules are in its `TASK-HEADER.md`). Cases are `argv` and `env` entries of a print case.
- Choice options are parsed like `--forward-home-settings` (`FORWARD_HOME_SETTINGS_CHOICES` in `apps/cli/src/adapters/input/cli/hidden.rs`).
- The items of this row are listed in `research/surface.md` of the family folder.

## Open questions

None.
