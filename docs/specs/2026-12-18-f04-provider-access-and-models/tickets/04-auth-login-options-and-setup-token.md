---
id: f04-provider-access-and-models/04
type: story
title: "auth login options and setup-token match the reference"
status: ready-for-agent
blocked_by: [05]
covers: [R3, R5, R11]
areas: [access/command-line-sign-in]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: auth login options and setup-token match the reference

## Outcome

`auth login` starts the sign-in of a Claude subscription as the reference does, with `--claudeai`, `--email` and `--sso`, and refuses `--console` with a line that names the API key. `setup-token` prints a long-lived token once, for use on another machine. Demo path: run `ryuzi setup-token` against a loopback sign-in service, put the printed token into `RYUZI_OAUTH_TOKEN` and get a reply from the recording endpoint.

## Why

Row R3 is partial: no fixture records `auth login` and its options. Row R5 is unmeasured: Ryuzi lists `setup-token` and refuses it. ADR 0104 decides what each option does in Ryuzi. Since 2.1.345 the reference also answers `login` and `logout` typed as a command by naming `auth login` and `auth logout`, where it started a Session with that word as the prompt before (changelog 2.1.345). Spec: f04-provider-access-and-models R3, R5.

What the source of 2.1.337 shows, and the strings of 2.1.358 still hold (`chunk-vakqknqa.js`, `authLogin`; `chunk-48dbct1s.js`, `FAi` and `Qel`; `chunk-4kzdaxvx.js`, `setupTokenHandler`):

- `--claudeai` is the default. `--email` goes into the sign-in address as `login_hint`, and `--sso` as `login_method=sso`. `--console` with `--claudeai` is an error with exit status 1.
- The sign-in writes `Opening browser to sign in…` and `If the browser didn't open, visit:` with the address, asks for a pasted code, and ends with `Login successful.` A failure is one line on stderr that starts with `Couldn't log in:`.
- `setup-token` asks for the scope `user:inference` alone and for a lifetime of one year (`expires_in` in the exchange of the code). It tells a user who has a credential in the environment that the command makes a new one. At the end it shows the token, `Store this token securely. You won't be able to see it again.` and the variable to set.

The harness records no sign-in and opens no window, so a recording ends before the browser. The rest is tested against a loopback sign-in service.

## Interfaces

Consumes (exists at this ticket's base):
- Ryuzi's own sign-in to a Claude subscription, its page for a pasted code, its warning of ADR 0014, and the loopback sign-in service of its tests (existing, `crates/ryuzi-engine/src/adapters/output/enrollment.rs`).
- `auth login <provider>` with `--account`, `--method`, `--replace` and `--no-browser` (existing, R53).
- `RYUZI_OAUTH_TOKEN` signs a run in, with no saved account and no refresh token (from 05).
Produces (exact, because 09 builds on it):
- `the Console line`: the one line that refuses a sign-in to the Anthropic Console. It says that Ryuzi has no such sign-in, and that an account there is used through an API key, which `ryuzi auth login anthropic --method api_key` saves and `ANTHROPIC_API_KEY` gives for one run.

## Acceptance criteria

- [ ] AC1 The reference's output and exit status for the forms that end before any browser or network step are recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder: `auth login --console --claudeai`, `auth login --help`, `setup-token --help`, `setup-token` with one extra argument, and `login` and `logout` as the only argument, each at a terminal and with stdout in a pipe. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recording, when each of those forms runs in Ryuzi, then stdout, stderr and the exit status equal the recording after the substitution of the product's name and commands (ADR 0003), nothing is saved, no Session starts and no request is sent. Verify: a test per form at the executable seam compares its fixture.
- [ ] AC3 Given `auth login` without a Provider, alone or with `--claudeai`, `--email a@b.example` or `--sso`, or the same options after `anthropic`, then the warning of ADR 0014 comes first, the sign-in of a Claude subscription starts with the lines named above, and its address holds `login_hint` and `login_method=sso` exactly when the option was given. When the sign-in ends, the account is saved as `auth login anthropic --method oauth` saves it, and the exit status is 0. Given one of the four options with another Provider or with `--method api_key`, then the command is refused with exit status 1 and names the option. Verify: a test at the executable seam reads the printed address, and one against the loopback sign-in service reads the saved account.
- [ ] AC4 Given `auth login --console`, with or without `anthropic`, then the Console line stands on stderr, the exit status is 1, nothing is saved and no request is sent (ADR 0104). Verify: a test at the executable seam.
- [ ] AC5 Given `setup-token` and a loopback sign-in service, when the sign-in ends, then stdout holds the token and one LF and nothing else. The warning, the sign-in address, the sentence on storing the token and the line on `RYUZI_OAUTH_TOKEN` stand on stderr, and the exit status is 0. The exchange asks for the scope `user:inference` and for 31536000 seconds. Verify: a test at the executable seam reads stdout as bytes and the requests of the service.
- [ ] AC6 Given the same run, then the token is in no file of the profile, in no log with `--debug` on and in no Session record, and the accounts that were saved before are unchanged. Given a refused or cancelled sign-in, then stdout is empty and the exit status is not 0. Ctrl+C or Ctrl+D pressed twice while the command waits for the code cancels it (changelog 2.1.339). Verify: the test of AC5 searches every file of the profile for the token, a second case refuses the exchange, and a third presses each key at a terminal.
- [ ] AC7 Given the token of AC5 in `RYUZI_OAUTH_TOKEN`, when `ryuzi -p` sends a prompt to the recording endpoint, then the request carries it and the reply is printed. Verify: the test of AC5 goes on with this run.
- [ ] AC8 Given `RYUZI_OAUTH_REFRESH_TOKEN` and `RYUZI_OAUTH_SCOPES` and a loopback sign-in service, when `auth login` runs without a Provider or for `anthropic`, then no browser opens and no address is printed, the service gets one exchange of that refresh token with those scopes, the account is saved as in AC3 and the exit status is 0. Given the refresh token without the scopes, then stderr and the exit status equal the case `login-refresh-no-scopes` of `tests/fixtures/access/oauth-variables-and-federation-print.json` under the Ryuzi names, and no request is sent. Neither variable is read by another command, and the refresh token is in no log. Verify: a test at the executable seam against the loopback sign-in service.
- [ ] AC9 The ledger rows of R3, R5 and R11 name the new tests as proof, and each gap says only what a live sign-in cannot prove (ADR 0014, ADR 0017). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider and a loopback sign-in service. A live sign-in is checked only until login succeeds and one prompt gets a reply (ADR 0014), and only with the owner's go-ahead.

## Edge cases to pin

- The reference's own exchange of a refresh token from the environment was not recorded: it calls a fixed public host. What AC8 says of it comes from the source (`chunk-vakqknqa.js`, `authLogin`).
- The token stands on one line whatever the width of the terminal, so that it can be copied whole (changelog 2.1.352).
- `ryuzi -p login` stays a prompt: only the word as a command is answered.
- `auth login <provider>` with neither `--method` nor one of the four options keeps its default, the hidden question for an API key, because scripts pipe a key to it (R53).
- `setup-token` with stdout in a pipe works the same: a person still finds the address on stderr.

## Scope

Owns: access/command-line-sign-in.
Touches shared: `apps/cli/src/adapters/input/accounts.rs`, `apps/cli/tests/cli_auth.rs` (new cases), and `apps/cli/tests/provider_accounts.rs`, whose case of a bare `auth login` expects `Specify a provider.` today.
Out of scope: the vendor's own sign-in endpoints (withdrawn R45), gateway sign-in (31), `forceLoginMethod` (09), and a client's `claude_authenticate` (f11-peer-and-control-protocols/43, which refuses a sign-in to the Anthropic Console too).

## Open questions

None.
