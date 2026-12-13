# P15 review verification

The review baseline was `557c85f`. Its 19 print Session tests passed. New checks reproduced ordinary words being masked for short keys, credentials collapsing whole export rows, dropped tabs, Edit reusing a Read from before `/clear`, unsupported link publication, and the fork prompt ID appearing on tool results. A print fork showed identical environment binding tags on both Session files. A reopened thinking-only reply whose block had been removed replayed an empty assistant message.

| Review item | Verification |
| --- | --- |
| F1, F12, S1, S2 and N7 | Short values stay in ordinary text and are masked in named credential fields and authorization values. The process-local mask handles long multibyte credentials, configured keys before login, and rotated subscription grants through the outgoing credential. Each distinct byte length scans a rolling window and checks candidates with a keyed hash. Print and conhost tests check that the live request and saved or resumed content use the intended values. |
| F4, F11 and S3 | The export keeps the text around each credential and retains interior tabs. A service prefix with no token body stays readable. A recording clipboard dependency receives the same bytes as file export. |
| F5 and Session grants | The first Edit after clear needs a Read in the new Session. Temporary folder and read grants expire. The scoped checks preserve configured directories and lasting permissions. Since 2026-12-14 only the read state is reset: folder grants, the Session's allow rules and the permission mode stay through `/clear`, as the comparator keeps them ([ticket 34](../issues/34-approve-or-deny-a-particular-action.md)'s comment of that date). |
| F8 and S8 | Link failures are injected with `Unsupported` and `InvalidInput`. A staged file still publishes, and another attempt with the same destination leaves its contents intact. Journal forks and new exports use this publisher. |
| F9 and S4 | A fork gives the copied user records and the first new prompt the same concrete prompt ID. Repairs, tool results and later prompts have no inherited ID. Environment recipient tags differ by Session and a same-recipient fork still resumes. Corrupting the profile binding key makes headless resume fail before dispatch. Saved account revisions and changed endpoint consent also pass. A fork omits unverified inherited binding metadata and retains copied content and ancestry. |
| Signed thinking | A record whose only signed thinking block was removed retains its identity in the journal and is skipped by replay. Existing recovery supplies the no-response record if the Turn still needs one. |

## Session and export coverage

- Print checks compare ordered requests and copied content and ancestry. A transient `-c` opens the newest fork. The fork-of-fork check verifies original assistant request Session IDs.
- Conhost checks compare the restored parent prompt and reply, ordered fork requests, copied records, and unchanged parent bytes. The changed endpoint is declined before dispatch.
- Conhost checks cover the dialog and overwrite focus, the date/time and slug format, return to the current name, cancellation, and a unique overwrite result. A duplicate preserves the first file. Export to a missing subdirectory keeps its specified extension.
- The clear exit hint names the new Session. `--continue` restores its clear row, and resuming the old Session restores its export rows. The recording Provider receives neither command. Unit checks cover the 40–45 character width boundary, extension addition, absolute and parent-relative paths, the Windows slash spellings, overwrite, and directory refusal.

All checks used isolated test directories and a loopback Provider or in-memory doubles. The runs used `cargo test -j 2 --locked` and passed 14 focused unit checks, all 20 tests in `--test sessions`, and all six tests in the explicit `--test terminal_sessions -- --ignored` conhost lane.

The checks did not use the host clipboard, a physical FAT/exFAT volume, or a live subscription. End-to-end refresh is represented by a rotated grant in the outgoing-credential test. Provider acceptance of earlier tool-use messages whose signed thinking was removed remains unverified. No throughput benchmark was run. Picker naming of forks, symlink export behavior, comparator usage/cost, and an exact byte comparison of the full comparator export remain outside these checks.

## Combined review

The empty-shell probe reproduced creation of the 32-byte binding key before any record. The [profile export test](../../../tests/terminal_sessions.rs) now checks that an idle launch creates no key, a new named text export under the profile succeeds and even a confirmed overwrite leaves existing profile content alone. The shared print assertions permit the specific binding key only when the expected journal also exists. The [Session checks](../../../tests/sessions.rs) check its size, per-Session binding and the response to a damaged key.

Follow-up cases cover ordinary words after “basic”, named JSON fields, query assignments and actual authorization headers. The [context test](../../../tests/terminal_context.rs) compares the advertised working directories before and after clear. It keeps the settings folder and drops a folder approved at launch. A new [Actions test](../../../src/application/tools.rs) reads the same child twice, clears the Session and receives the child's instructions again.

The fallback for publication uses a no-replace rename on Windows, Linux, Android and Apple targets. Platforms without this implementation fail the fallback instead of exposing a partial file. Only Windows ran here.

## Independent recheck

Four regression checks reproduced the failures at `7e2ccc4`. All passed after the changes.

| Review item | Verification |
| --- | --- |
| R1 | Exports preserve the two reported dotted identifiers. Standalone and dash-prefixed JWTs and two-part web tokens are still masked. |
| R4 | Short known values are masked in named fields, credential flags, `key` query assignments, curl user passwords, authorization headers and standalone Bearer examples. The checks preserve prose, quoted values that contain additional text, and dotted or slash-separated continuations. A final period or slash can end an unquoted example. Structured authorization fields also mask a known Basic or Bearer value. |
| R5 | Exports preserve ordinary prose containing “bearer” or “basic”. Real authorization headers, including JSON forms, and standalone Bearer values that match the existing token detection rule are masked. |
| R6 | A saved key is included in the process-local mask when its Provider refuses login. |
| R7 | The Windows check calls `Protected::plan_key` with a pinned credential after another store writes a rotated synthetic grant. The request key uses the new access token, keeps the same account and revision, and adds both rotated tokens to the mask. The outgoing-credential unit also covers its rotation callback. |

All 17 focused masking checks passed. All seven `terminal_sessions` conhost checks passed with isolated profiles and a loopback Provider. The conhost tests compare every line in the first two export files with the expected Ryuzi transcript, including the 80-column wrap and duplicate refusal. Forks restore the recorded completion row. The subscription check uses a locally rotated grant. An external OAuth refresh and native clipboard transfer remain unverified.

The [Anthropic serialization test](../../../src/adapters/output/anthropic.rs) also checks an emptied thinking-only record between two prompts. On resume the adapter joins the prompts into two ordered text blocks in one user message and then sends the answer. This exercises local serialization. Hosted acceptance of a prior tool use after a signed block is removed remains unverified.

## Checks after the second review

A [quoted-prose regression](../../../src/application/chat/tests.rs) reproduces a short configured value being masked in a book title. Quotes alone no longer imply an authorization field. The same checks cover named Token, Basic and Bearer values in both strings and structured input. The [export tests](../../../src/adapters/input/tui/tests.rs) cover JSON whitespace, an empty header followed by prose, an opaque header value and ordinary identifier segments beginning with `ey`. A prefix check still misidentified `service.eyJSONParser.encryption_keys.rotation_policy` and missed a JSON header containing a space. The export now verifies the Base64URL header decodes to a JSON object before treating a dotted value as a web token. The tests also cover quoted Digest parameters and preserve the surrounding command, adjacent JSON fields and following line. The broader command-line rule is unchanged. This is pattern matching, with no claim to recognize every credential format.

A longer temporary path also exposed a single-line wait in the [terminal export check](../../../tests/terminal_sessions.rs). The console stays at 120 columns when the longest success message fits. Otherwise the test widens it for the complete path. A second view at 80 columns supplies the exact wrapped receipt that must appear in the file. The fixture-sized boundary checks still exercise the wrap independently.
