# P15, P17, P25 and P29 review follow-up

The [recheck of 7e2ccc4](p15-p17-p25-p29-recheck.md) records the later findings, the large-folder comparison and the final verification.

This report follows the [first review](p15-p17-p25-p29-review.md) of `557c85f`. The owner supplied three further reports, `p15-p17.md`, `p25-p29.md` and `standards.md`. Their finding IDs are mapped to checks and limitations in the four evidence records below. Two independent reviewers examined the combined changes through `c583aaf`. Commit `e33e0cb` addresses their code findings and the final compaction decision. This report completes the ticket links.

## Scope on rewrite/p15-p17-p25-p29

| Ticket | Outcome |
| --- | --- |
| [P15](../evidence/P15-review.md) | Preserve readable exports and fork ancestry. Mask known values at least 16 bytes long anywhere, and shorter ones in credential contexts. New journals and resumed requests use the masked text. Leave existing journal records alone. Bind environment recipients per Session and reset temporary grants on clear. |
| [P17](../evidence/P17.md) | Make the read-only memory viewer navigable and show actual sources and counts. Save repairs before a summary, retain visible introduction and closing prose, and discard analysis. Reject a malformed summary without replacing history. The repeat comparison with Claude Code 2.1.337 checked the next request and the request after restart. |
| [P25](../evidence/P25-review.md) | Validate destinations before dispatch, normalize domain rules and keep approval scoped. WebFetch follows same-origin redirects without a hosted domain check. Only explicit permission releases an isolated WebSearch query to Anthropic. |
| [P29](../evidence/P29-review.md) | Discover user contributions under the profile. Revalidate the selected contribution on dispatch, including after reload or transfer. Ignore permission grants in skill metadata. Count available contributions and reject stale selections. |

[ADR 0055](../../../docs/adr/0055-keep-inspection-read-only-and-grants-explicit.md) records the owner choices and differences from the comparator. The four tickets have recorded clearance. Integration remains pending for each ticket until the owner integrates the branch.

## Standards

The reviewer identified four concrete issues and two design suggestions.

1. Clearing a Session left the child instruction cache populated. Under [ADR 0026](../../../docs/adr/0026-read-agents-md-where-the-comparator-reads-claude-md.md), the first Read in the new Session should attach the child's instructions again. [Actions](../../../src/application/tools.rs) now resets the cache to launch sources and checks the repeated Read across clear.
2. A short known credential followed by another query parameter could survive an explicit assignment. The [mask](../../../src/application/chat/mask.rs) now recognizes the query delimiters under ADR 0055.
3. Publication without a hard link could expose a partial file on non-Windows systems. The [publisher](../../../src/adapters/output/files.rs) now uses a no-replace rename on supported systems and fails safely where that fallback is unavailable.
4. All four ticket comments pointed at a missing follow-up report. These links now resolve here.
5. Possible duplication in hostname validation led to a [shared predicate](../../../src/domain/permission.rs) for application validation and the HTTP adapter.
6. The same invocation fields crossed several layers separately. [The shell](../../../src/adapters/input/tui.rs) now passes the selected invocation to the worker as a unit.

## Spec

The reviewer raised five issues. Four led to changes and the fifth to a reference check and regression test.

1. A folder approved at launch survived clear despite the [Session-only decision](../../../fixtures/authorization/read-outside-prompt-120x40.json). [The terminal test](../../../tests/terminal_context.rs) checks that the Model loses the temporary folder and retains settings directories.
2. Ordinary prose after “basic” could be masked while a JSON `apiKey` field was missed. Short Basic values now require an authorization header and the mask recognizes camel-case credential fields.
3. The menu promised editing through `/memory`. [Discovery](../../../tests/terminal_discovery.rs) now expects “Inspect loaded instruction files”.
4. Malformed UTF-8 could dispatch with replacement characters. [Command loading](../../../src/adapters/output/commands.rs) now rejects malformed or oversized prompts.
5. The [ASCII limits fixture](../../../fixtures/authorization/webfetch-limits-print.json) could suggest a byte cap for HTML conversion. In 2.1.337 the reference decodes before slicing the string. The [adapter check](../../../src/adapters/output/web_fetch.rs) distinguishes UTF-16 units from bytes and code points. The conversion limit stays at 1,048,576 UTF-16 units. The network body limit is 10 MiB.

## Combined verification

The first combined run exposed profile assertions in 16 print and 11 stream tests. They treated the new binding key as an unexpected file. An idle launch now creates no key. The common comparison allows that file only alongside a journal, and separate checks cover the 32-byte key, corruption and profile overwrite protection. Three discovery cases missed expected rows in the first concurrent run. All 19 ignored discovery tests passed together on the repeat run. The earlier misses indicate timing sensitivity under load.

| Command | Result |
| --- | --- |
| `cargo test --locked --no-fail-fast -j 4` | 933 passed, including 702 unit tests. Cargo ignored 141 tests by default. |
| `cargo test --locked --no-fail-fast -j 2 --test terminal_compaction --test terminal_context --test terminal_sessions --test terminal_skill_reload --test terminal_plugins -- --ignored --test-threads=3` | 29 passed. |
| `cargo test --locked -j 2 --no-fail-fast --test terminal_web_fetch --test terminal_web_search -- --ignored --test-threads=1` | 2 passed. |
| `cargo test --locked -j 2 --test terminal_discovery -- --ignored --test-threads=3` | 19 passed. |
| `cargo test --locked --manifest-path tools/mock-provider/Cargo.toml -j 2` | 21 passed. |
| `cargo test --locked --manifest-path tools/conpty-capture/Cargo.toml -j 2` | 2 passed. |
| `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -j 4 -- -D warnings`, `git diff 557c85f --check` | Passed. |

The three explicit terminal runs account for 50 of the 141 ignored tests. The other 91 remain outside this run. The six clearance records parse and their referenced evidence, test files and named checks resolve. The WebFetch redirect check now points to the table that exercises changed hosts, changed ports and the redirect limit.

All terminal checks here used Windows conhost and controlled receivers. The clipboard used a recording double. The checks did not cover a physical FAT or exFAT volume, non-Windows publication, Windows Terminal, live Provider execution, or every cancellation timing. A system resolver call can outlast a cancelled fetch. The standalone skills panel and print skill invocation remain outside P29's interactive entry. The evidence records list additional limits and distinguish reference measurements from local checks.

Standards had six findings including two suggestions, with child instructions lost after clear the most consequential. Spec had five findings, with the temporary directory grant surviving clear the most consequential. Both issues have regression coverage.
