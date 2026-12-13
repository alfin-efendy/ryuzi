# P15, P17, P25 and P29 recheck

On 2026-12-13 the owner supplied `recheck-p15-p17.md` and `recheck-p25-p29.md` for `7e2ccc4`. This report follows the [earlier branch review](p15-p17-p25-p29-follow-up.md). The recheck reported no blocking items. All four should-fix items were addressed in `db0e962`. Two independent reviews of that commit led to the changes in `ac43990`. The owner asked to follow 2.1.337 for large command folders. The final implementation in `be4ef7c` follows the [six paired checks](../evidence/P29-review.md#large-command-folders-and-links). All six clearances remain in scope. Integration is pending on all four tickets.

## Owner reports

| Entry | Outcome |
| --- | --- |
| [P15](../evidence/P15-review.md) | R1 preserves ordinary dotted identifiers. R4–R6 cover credential flags, named values, ordinary prose, authorization headers and saved keys when login fails. R7 exercises rotation through the saved grant and checks the outgoing credential. A separate check confirms how the Anthropic adapter serializes adjacent prompts when a thinking-only record becomes empty. |
| [P17](../evidence/P17.md) | R2 uses the measured home-relative profile in the selector. R3 records the window label and deferred tool section in [ADR 0055](../../../docs/adr/0055-keep-inspection-read-only-and-grants-explicit.md) and verifies them on conhost. R7 also covers compaction after a prompt with no answer. |
| [P25](../evidence/P25-review.md) | Items 4 and 6 cover Unicode and Punycode domain rules, including right-to-left labels, and visible escapes for formatting controls in consent dialogs. The owner chose both spellings for deny, ask and allow. Local checks also cover invalid origins, binary cleanup, and cancellation of the summary. The [WebSearch comparison](../evidence/P25-web-search.md) found an ordering difference and confirmed the correction in five pairs against 2.1.337. |
| [P29](../evidence/P29-review.md) | Items 1–3, 5 and 7–9 cover explicit menu selection after Tab, shared profile roots, linked folders and duplicate command paths, the reason for a stale refusal, profile location, test isolation and idle observation. Existing selections cannot silently switch to another contribution. The alias and substitution cases have focused checks. |

## Standards

The second review of the fixes identified three concrete findings and one design suggestion. Two more findings arose during the comparison of large command folders.

1. A quoted title containing “Bearer instruments” could be altered permanently when the short configured value was “instruments”. [Short-value checks](../../../src/application/chat/tests.rs) now preserve that title. A quote alone supplies no credential context.
2. The [export matcher](../../../src/domain/secret.rs) treated some identifiers starting with `ey` as web tokens. Requiring only an `eyJ` prefix still misclassified a name and missed a possible space in a real header. Dotted matches now require a decoded JSON header object.
3. The authorization parser could consume the first word of a new line. It now uses horizontal spacing and tests empty headers.
4. Two profile path expressions duplicated existing file names. The [settings](../../../src/adapters/output/settings.rs) and [plugin](../../../src/adapters/output/plugins.rs) adapters now share their respective path helpers with the isolated checks.
5. The first revision of command traversal also removed the agent root limit. The [file adapter](../../../src/adapters/output/files.rs) now keeps the 100,000-entry limit specific to the agent scan. A reduced-limit test covers exact and excessive counts.
6. A deep junction could prevent a later, shorter path from reaching additional commands. The scan records how much depth remains at each directory and revisits it when more depth is available. A junction test reproduced the missing descendant and passes after the fix.

## Spec

The second review of the fixes identified three findings.

1. A JSON space after the colon could leave the authorization value visible in file and clipboard exports. The [tests](../../../src/adapters/input/tui/tests.rs) cover compact and spaced fields, token schemes, a plain header value and quoted Digest parameters. Surrounding text and the following line survive.
2. A dotted identifier beginning with `ey` in its second segment was still masked. The header check above covers both reviewers' examples, including names beginning with `eyJ`. It leaves command argument behavior unchanged.
3. Discovery spent its traversal budget on unrelated subtrees, while named validation skipped them. A two-folder check on the intermediate implementation reproduced the disagreement. Both now visit the same entries, and named validation only reads matching prompt bodies. The [reference checks](../evidence/P29-review.md#large-command-folders-and-links) showed that 101,000 unrelated files still leave commands available. Both operations now select the same path per physical command before filtering. [Tests](../../../src/adapters/output/files.rs) distinguish copies from links and verify that a removed alias becomes ineligible.

## Verification

The combined run used `be4ef7c`, Windows conhost and isolated temporary profiles. The two reviewers checked their original examples on `ac43990` and reviewed the command scan again on `be4ef7c`. The final review found no outstanding items for the measured cases.

| Check | Result |
| --- | --- |
| `cargo test --locked --no-fail-fast -j 4` | 963 passed, including 732 unit tests. Cargo skipped 141 by default. |
| `cargo test --locked -j 2 --no-fail-fast --test terminal_compaction --test terminal_context --test terminal_plugins --test terminal_sessions --test terminal_skill_reload -- --ignored --test-threads=3` | 29 passed. |
| `cargo test --locked -j 2 --no-fail-fast --test terminal_web_fetch --test terminal_web_search -- --ignored --test-threads=1` | 2 passed. |
| `cargo test --locked -j 2 --test terminal_discovery -- --ignored --test-threads=3` | 19 passed on the repeat run. |
| `cargo test --locked -j 2 --manifest-path tools/mock-provider/Cargo.toml` and the same command for `tools/conpty-capture/Cargo.toml` | 21 and 2 passed respectively. Both packages also passed formatting and Clippy with warnings denied. |
| `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -j 3 -- -D warnings` and `git diff 7e2ccc4 --check` | Passed. |

Across the root and helper packages, 1,036 distinct tests passed. The terminal runs covered 50 of the 141 tests skipped by default. The other 91 were outside this verification. Repeated runs and the separate paired comparisons are excluded from this total.

The long root exposed a second single-line wait in the export test. The test now makes room for the full absolute path, captures the actual 80-column view for the file comparison and retains the independent wrap checks. The memory and export tests passed with both the long root and a short root at 120 by 40.

The first discovery run used the same long root. Its directory letters created extra fuzzy matches for `@shared`, violating the fixture's explicit path precondition. An argument-row snapshot also missed its expected row during concurrent execution and passed when rerun alone. A neutral root allowed all 19 discovery checks to run. On `be4ef7c`, two concurrent captures still showed the previous selection after Down and a blank row when typing reopened the menu. The two tests passed serially, and all 19 then passed together in a fresh run. The [test follow-up](../../../tests/terminal_discovery.rs) waits for the new highlight, the reopened menu and the last draft row before comparing the screen. These three checks also passed together after that change. No fixture assertions were removed.

All service responses were local and synthetic. Live subscription behavior, external OAuth refresh, native clipboard access, every cancellation timing, Windows Terminal and physical filesystems without hard links remain unverified. The separate skills panel and print invocation remain outside P29. No raw captures are part of this report.

Standards had six findings including one suggestion, with alteration of durable prose the most serious. Spec had three findings, with disclosure of a spaced authorization value the most serious. Both have regression checks.

## Third review

On 2026-12-13 the orchestrator reviewed `d674dc7`. Every item of the recheck was resolved or recorded. The owner asked it to fix its new findings itself. Each of the four below failed a check before its change and passes after it.

| Entry | Finding | Change |
| --- | --- | --- |
| P25 | A rule such as `WebFetch(domain:*.ex*.com)` did not match `a.example.com`. After a leading `*.`, the remaining labels were compared as literal text, so a deny or ask rule of that form never applied. | By a static reading of 2.1.337 (`chunk-1p5983y6.js`), each of those labels is a glob. The [matcher](../../../src/domain/permission.rs) now reads them so in both rule forms, and its table has five more cases. The comparator was not run for these forms. |
| P15 | An export showed a Basic credential in a field other than `Authorization`, such as `X-Upstream-Authorization: Basic …`, and a Bearer value of 8 to 15 units. `7e2ccc4` masked both. | The [export rules](../../../src/domain/secret.rs) mask a Basic value that decodes to a user name, a colon and a password, and a Bearer value of eight units or more that holds a digit or `=`. A word that follows either scheme in prose has neither shape. |
| P15 | An export changed prose after `Authorization:`. The first word became `<token>`, and a sentence that started with `Digest` lost the rest of its line. | Without a Bearer, Basic or Token scheme, the rule masks only a value shaped like a credential, including one after another scheme's name, such as `ApiKey`. A Digest value needs a parameter. |
| P15 | A configured key shorter than 16 bytes stayed in new Session records after `Bearer` in a field other than `Authorization`, such as `X-Auth: Bearer K` or `AUTH="Bearer K"`. `7e2ccc4` masked it. | The [short-value check](../../../src/application/chat/mask.rs) accepts a scheme assigned to any field. `Use Bearer K for the gateway.` stays as written, as [ADR 0055](../../../docs/adr/0055-keep-inspection-read-only-and-grants-explicit.md) allows for prose. |

The review left these as they are, for the owner to decide:

- With the draft `/setup`, Enter opens the account setup even when Down has moved the highlight to another row, such as a `/setup-db` skill. The shortcut predates the four tickets.
- An agent folder with more than 100,000 entries below it now lists no agents and shows no notice. Before this branch the agent scan had no limit.
- The consent panels also escape the zero-width joiner and non-joiner, so an emoji sequence in a prompt shows `\u{200d}`.
- A short configured key stays visible after names outside the list in the short-value check, such as `DB_PASSWORD`, `GITHUB_TOKEN` and `client_secret`.
- The export test in [`terminal_sessions`](../../../tests/terminal_sessions.rs) takes its expected 80-column receipt from the product's own screen.

Checks on `e69d04a`, on Windows conhost with isolated temporary profiles:

| Check | Result |
| --- | --- |
| `cargo test --locked --no-fail-fast` | 963 passed. Cargo skipped 141 by default. |
| `cargo test --locked --no-fail-fast --test terminal_sessions --test terminal_compaction --test terminal_skill_reload --test terminal_web_search --test terminal_web_fetch --test terminal_discovery -- --include-ignored --test-threads 1` | 49 passed under a neutral test root. |
| `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` | Passed. |

The same terminal run on `d674dc7` under a long test root passed 48. `agent_rows_in_the_mention_list` stopped at its path precondition there, as in the first discovery run above.
