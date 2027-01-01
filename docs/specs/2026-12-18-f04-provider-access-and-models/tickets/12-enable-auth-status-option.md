---
id: f04-provider-access-and-models/12
type: story
title: "--enable-auth-status reports the sign-in progress of a programmatic run"
status: ready-for-agent
blocked_by: [02, 10]
covers: [R20]
areas: [access/auth-status-option]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: --enable-auth-status reports the sign-in progress of a programmatic run

## Outcome

`--enable-auth-status` makes a stream-json print run write an `auth_status` record for each step of a sign-in that the run performs itself. Demo path: run `ryuzi -p --output-format stream-json --enable-auth-status` with an `apiKeyHelper` script that fails, and read the `auth_status` records.

## Why

Row R20 is unmeasured: nothing records the option, and Ryuzi refuses an invocation that uses it. Spec: f04-provider-access-and-models R20 (the record shape is F01's, f01-cli-and-print R44).

In the reference the progress comes from three steps that a run performs itself: a failing `apiKeyHelper` script (`chunk-48dbct1s.js`: "apiKeyHelper failed:", error source "apiKeyHelper"), the AWS refresh script and the GCP refresh script (`chunk-48dbct1s.js`: "Running AWS auth refresh command", "Running GCP auth refresh command"). The option subscribes the run to those steps, and each change writes `{type:"auth_status",isAuthenticating,output,error,error_source,uuid,session_id}` (`chunk-jweyq8hm.js`). Ryuzi has none of the three steps at this ticket's base, so the ticket waits for 02 and 10.

## Interfaces

Consumes (exists at this ticket's base):
- An `apiKeyHelper` script in the settings supplies the key of a request (from 02).
- The refresh scripts of a cloud platform run before its requests, as 10 records them (from 10; its Outcome names the refresh scripts).
- The stream-json record writer of the executable (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `auth_status` records in a stream-json print run with the option are recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, for three situations (an `apiKeyHelper` script that exits with an error, an AWS refresh script that prints one line and succeeds, and a GCP refresh script that prints one line and succeeds), and for the same runs without the option. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the option and a failing `apiKeyHelper` script, when Ryuzi runs, then the `auth_status` records and the exit status equal the recording, in order, and no key that a script printed appears in any record. Verify: a test at the executable seam compares the fixture, with a script that prints a known key.
- [ ] AC3 Given the option and a refresh script of each platform that prints one line and succeeds, when Ryuzi runs, then the `auth_status` records equal the recording, in order. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 Given the same runs without the option, or the option and no sign-in step, then no `auth_status` record is written and the run does not end in `ryuzi: unsupported invocation`. Verify: the same tests, second cases.
- [ ] AC5 The ledger row of R20 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider.

## Scope

Owns: access/auth-status-option.
Touches shared: the option parser (one option) and the stream-json record writer (the `auth_status` kind, which f01-cli-and-print/23 also delivers: whichever ticket lands second reuses the writer of the first).
Out of scope: the keys and the order of the `auth_status` record beyond what the recording shows (f01/R44), the sign-in flows of a subscription (05) and the control request that starts one (F11).

## Hints (may be stale)

The recording harness cannot run a script that the reference starts inside its sandbox. Write those cases anyway, and have them run outside the sandbox as the harness's rules say.

## Open questions

None.
