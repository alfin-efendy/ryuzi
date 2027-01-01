---
id: f04-provider-access-and-models/23
type: story
title: "Fast mode is turned on or off per Session or saved"
status: ready-for-agent
blocked_by: []
covers: [R39]
areas: [thinking/fast-mode]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: Fast mode is turned on or off per Session or saved

## Outcome

`/fast`, `--fast-mode` and the fast-mode settings turn fast mode on or off. Demo path: run `/fast on` in the shell against the mock Provider, send a prompt and read the `speed` member of the next Messages request.

## Why

Row R39 is unmeasured: nothing records fast mode, and Ryuzi lists `/fast` with no effect and refuses `--fast-mode` (`ryuzi: unsupported invocation`). Spec: f04-provider-access-and-models R39.

Changes of the reference after 2.1.337 that the recording takes in: switching fast mode off holds for the rest of the running Turn and for sub-agents (changelog 2.1.354), `/model` and `/fast` no longer say that fast mode is on when it is not (changelog 2.1.341), a Model that cannot run fast is told with a row such as `Fast mode setting is on (/fast). Opus 5.6 runs at standard speed.` (strings 2.1.358), and a subscriber is told that fast mode draws from usage credits, at the start when it is on and in `/fast` (changelog 2.1.345).

## Interfaces

Consumes (exists at this ticket's base):
- The `/fast` entry of the command list, which has no effect today (existing).
- The beta selection of the Anthropic module, which already adds `fast-mode-2026-02-01` when a request body names `speed: fast` (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for these items of `research/surface.md` is recorded as a fixture beside the existing ones: `/fast` (with `on`, `off` and no argument), `--fast-mode` (with `on` and `off`), the settings `fastMode` and `fastModePerSessionOptIn`, and the variables `CLAUDE_CODE_DISABLE_FAST_MODE`, `CLAUDE_CODE_SKIP_FAST_MODE_ORG_CHECK` and `CLAUDE_CODE_SKIP_FAST_MODE_NETWORK_ERRORS`. The recording goes through the comparator probe harness: print mode and a terminal at 120x40, a scripted mock Provider on loopback, an API key that is not real, no sign-in and nothing read from the user's home. The reference asks the vendor's hosted service whether the organization allows fast mode, and that service does not run there, so the recording sets `CLAUDE_CODE_SKIP_FAST_MODE_ORG_CHECK`. It also holds fast mode turned off while a Turn waits for a tool and while a background sub-agent works, with the requests that follow; a start with `fastMode` saved on a Model that runs fast and on one that does not; the members `fast_mode_state` and `fast_mode_disabled_reason` of the JSON result and of `system/init` in each state; and the subscriber's notice, for which the case sets `CLAUDE_CODE_OAUTH_TOKEN` to a token that is not real. The fixture names every availability state it could not reach. The raw capture stays outside the repository and the fixture names its evidence ID. Verify: manual: the fixture exists, and the pull request names the recording steps, the reference build used and the states not reached.
- [ ] AC2 Given the recordings, when fast mode is turned on, off or saved on an Anthropic Model, then the cells of `/fast`, the saved `fastMode` and `fastModePerSessionOptIn` members of the user's settings file, the `speed` member of the Messages request and the `fast-mode-2026-02-01` flag of its `anthropic-beta` header equal the recordings, and `--fast-mode` no longer ends in `ryuzi: unsupported invocation`. Verify: a test at the terminal seam and one at the executable seam compare each fixture.
- [ ] AC3 Given a Model of a Provider other than Anthropic, when fast mode is asked for, then it is not turned on, the answer is the reference's answer for a provider that is not first party (`Fast mode is not available on this provider`, chunk-48dbct1s.js, reason `not_first_party`), and the request carries no `speed` member. Verify: a test at the terminal seam with a mock OpenAI Provider.
- [ ] AC4 Given `RYUZI_DISABLE_FAST_MODE`, `RYUZI_SKIP_FAST_MODE_ORG_CHECK` or `RYUZI_SKIP_FAST_MODE_NETWORK_ERRORS` set, then the shell behaves as the recording shows for the comparator's name, and with the `CLAUDE_CODE_` name set instead it behaves as with no variable set (ADR 0004). Verify: a test per variable.
- [ ] AC5 Given fast mode turned off while a Turn waits for a tool's result and while a background sub-agent works, then the next request of each carries no `speed` member and no `fast-mode-2026-02-01` flag. Verify: a test at the recording endpoint holds a reply, turns it off and reads the requests of both.
- [ ] AC6 Given a saved `fastMode` and a Model that does not run fast, then the Session keeps the chosen Model, its requests carry no `speed` member, and the header, `/model` and `/fast` show the recorded row. In every state `fast_mode_state` and `fast_mode_disabled_reason` say what the request carried (ADR 0020, as amended 2027-01-01). Verify: a test at the terminal seam and one at the executable seam compare the fixture.
- [ ] AC7 Given a signed-in Claude subscription and fast mode on at the start, then the notice `Fast mode is on and draws from usage credits` is drawn with its second part, and `/fast` holds `Fast mode draws from usage credits, even if your plan has usage left.` Given an API key, then neither is drawn. Where the recording could not reach the subscriber's state, the texts of 2.1.358's strings decide, and the gap of the ledger row says so. Verify: a test at the terminal seam with a synthetic Claude account.
- [ ] AC8 The ledger row of R39 names the new tests as proof. Its state is `delivered`, or `partial` with a gap that names exactly the states AC1 could not reach (product-parity D37). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. The option is observed at AS1 and the request at AS3. The fields compared are the functional ones: the Model, `speed` and the beta flag. Product names in the panel's texts are substituted as ADR 0003 does.

## Edge cases to pin

- `/fast` in print mode, where the reference reports `sdk_opt_in_required` (chunk-48dbct1s.js) unless `--fast-mode` opts in.
- A Model that does not support fast mode: the recorded answer.

## Scope

Owns: thinking/fast-mode.
Touches shared: the option parser (one option), and the beta selection in the Anthropic module that holds wire identity (ADR 0071).
Out of scope: the keybinding `chat:fastMode` (F02), and fast mode on the cloud platforms (deferred, R17). ADR 0020 fixes the two values of the JSON result at `off` and `sdk_opt_in_required` while Ryuzi cannot turn fast mode on. Its amendment of 2027-01-01 ends that with this ticket.

## Hints (may be stale)

The request body member and the options are named in `chunk-apeq4vjx.js` (`speed:"fast"`, `argumentHint:"[on|off]"`). The Anthropic request builder is `crates/ryuzi-engine/src/adapters/output/anthropic.rs`, and the beta selection is `select_plan_beta` in `crates/ryuzi-engine/src/adapters/output/anthropic/identity.rs`.

## Open questions

None.
