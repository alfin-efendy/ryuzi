# P29 review verification

Started at `557c85f`. This pass covers the interactive composer and its Provider exchange. The terminal checks use isolated profiles, Windows conhost at 120×40, and a loopback Provider where needed.

| Finding | Regression and result |
| --- | --- |
| P29-1 | The default-home conhost check missed both contributions before the fix. It found the command and skill under `~/.ryuzi/` and excluded the skill from bare home after the fix. The remaining conhost checks use `RYUZI_CONFIG_DIR`. |
| P29-2 | The Composer check originally returned the newly added same-name skill for the old command's selected row. It now retains the old file identity for validation. A new selection can choose the replacement. |
| P29-3 | The Transfer check originally sent the deleted skill to the second Provider. Approval now revalidates the selection. A stale selection sends no request, and the next submission requires its own approval. |
| P29-4 | The owner chose to keep Action decisions under the user's permission rules and approval. The conhost probe invokes a skill whose front matter names Bash, sees the normal permission prompt, presses Esc, and verifies that the marker was never created. |
| P29-5, P29-8 | The Esc regression originally sent the original arguments to the fallback command after the watcher published it. The restored draft retains the skill's identity. Its refusal uses the invocation's typed name and the shared suggestion and masked argument rendering. |
| P29-6 | After dismissing the menu, typing `/test` formerly produced an account action. The Composer check now selects the user prompt. |
| P29-7 | The deterministic watcher test originally reloaded at idle wake plus the debounce while the settle interval was pending. The fix preserves that settle and applies the debounce afterward. The real idle conhost case also exercises discovery of a deep command. |
| P29-9 | Before the fix the read checks accepted an oversized file and discarded malformed UTF-8. Contributions above 1 MiB are omitted without running a truncated prompt. Invalid UTF-8 stays ineligible for dispatch. A review regression prevents sending a modified prompt with replacement characters. Command walks allow 64 subdirectory levels and continue to follow linked directories while guarding ancestor cycles. |
| S5 | The worker handles live snapshots, new folder discovery, reloads, and validation. Local validation checks the selected name and its competing files. Plugin revalidation uses fresh prompt inventory and settings to preserve aliases, precedence, and enablement. It skips plugin agents, hooks, and MCP metadata. The initial catalog still loads before opening the composer. |
| S9 | The completed-skill probe waits for visible evidence of the watch refresh and the refusal. Negative waits check for unexpected menu rows throughout the observation window. The loopback mutation listener shuts down when the probe ends. |
| N5 | The plain-text Provider encoder accepts prompt text and an optional contribution body. The Provider adapter unit checks passed. |

The conhost checks also cover the user and project skill rows, a first-line description, the Tab hint and cursor, hidden and disabled slash invocation, the model-disabled file's exclusion from the reload count, `1 removed`, ordered attribution and prompt blocks on initial submission and reopen, positional substitution, and the argument suffix. The total counts available model-invocable local contributions before name precedence and excludes plugin contributions, following the recorded reload measurement.

The relevant records are [the original comparison](P29.md), [skills discovery](../../../fixtures/discovery/skills-120x40.json), [contributed command precedence](../../../fixtures/discovery/contributed-commands-120x40.json), [live reload](../../../fixtures/extensions/skill-command-added-while-running-120x40.json), [prompt exchange](../../../fixtures/extensions/slash-skill-and-command-print.json), and [skill front matter](../../../fixtures/extensions/skill-front-matter-print.json). The print fixtures supply the measured block order and substitutions for the interactive Provider checks.

This pass used Ryuzi and local mocks. Comparator timing tolerances, startup latency on remote drives, the depth and file limits on the comparator, the standalone `/skills` panel, print invocation, model-driven skills, plugin auto-watching, and Windows Terminal remain unverified. The plugin menu fixture uses described skills. Plugin skill execution, descriptions without front matter, alternate front matter boolean spellings, literal and out-of-range positional tokens, and complete mixed-source ordering were not measured here.

## Scoped checks

| Command | Passed |
| --- | ---: |
| `cargo test -j 2 --locked --bin ryuzi adapters::input::tui` | 216 |
| `cargo test -j 2 --locked --bin ryuzi adapters::output::` | 185 |
| `cargo test -j 2 --locked --bin ryuzi domain::command::` | 14 |
| `cargo test -j 2 --locked --test terminal_skill_reload -- --include-ignored --test-threads 1` | 11 |
| `cargo test -j 2 --locked --test terminal_plugins plugin_dir_commands_and_skills_in_the_menu -- --ignored --test-threads 1` | 1 |
| `cargo test -j 2 --locked --test terminal_discovery contributed_commands_in_the_default_renderer -- --ignored --test-threads 1` | 1 |

All scoped checks passed. Rustfmt on the changed Rust files and `git diff --check` also passed.

## Independent recheck of 7e2ccc4

- The composer regressions reproduced Enter invoking the Tab-completed command after Down highlighted another row, and a subsequent catalog refresh highlighting a replacement after the original selection was lost. Enter and Tab now honor the highlight after explicit navigation. Refreshes preserve the selected file and typed name. Repeated refreshes and cursor movement keep an unavailable selection pending for validation. Tab after a stale completion keeps that identity until the user chooses another row.
- Skills and commands use the first source for a shared physical root. When a profile and project share the same folder, its entries keep the user origin and count once. Tests cover launch at the root, a Workspace beneath the repository root, and discovery of a new shared watch folder.
- The [command folder comparison](#large-command-folders-and-links) below supersedes the intermediate entry limit. Command discovery and named validation now use the same ordered paths.
- A refused selection whose name now resolves to another entry asks the user to select it again. The transfer and restored draft checks still require successful validation before sending anything. The disabled-plugin test verifies the typed alias and masked arguments with a fixture profile passed to the worker.
- Focused unit checks cover precedence before reload counts, whole and positional substitutions, quoted words, and the unused-argument suffix. The idle conhost check now watches for an early match throughout the negative observation window.

The recheck passed 52 composer, 94 shell, 9 command and watcher, 4 file adapter, and 15 command catalog tests. The recheck used an isolated test root and profile. The initial unit run preceded the separate comparator measurements below. The standalone skills panel and print invocation remain outside this P29 entry.

The [discovery and validation checks](../../../src/adapters/output/files.rs) first exposed a discrepancy with a reduced entry limit. Named validation used to skip unrelated subtrees and admit a command missing from the menu. The intermediate fix in `ac43990` discarded a root that exceeded the limit. The owner then requested the behavior of 2.1.337. The comparison below supersedes that intermediate rule. User settings and plugin inventory resolve from the same profile paths during launch and refresh.

## Large command folders and links

On Windows conhost at 120×40, use the [P29 comparison setup](P29.md) with two small project commands, `aa-p29-first.md` and `zz-p29-last.md`. Check the first marker in the menu, run `/reload-skills`, check the last marker, then filter for `/p29-nested` in cases with nested markers. Submit the indicated command and compare the command tags and expanded text at the loopback Provider. The totals include 13 bundled skills only in the reference.

| Additional files under the project command root | Reference | Ryuzi | Selection sent to the Provider |
| --- | ---: | ---: | --- |
| 101 directories under `container/child`, each with 1,000 empty text files | 15 | 2 | `/zz-p29-last` |
| 101 junctions under `container/child` to one folder containing 1,000 text files and `p29-nested.md` | 16 | 3 | `/container:child:batch000:p29-nested` |
| Two junctions to the same folder containing only the nested command | 16 | 3 | `/container:child:batch000:p29-nested` |
| `bb-p29-nested.md` and `cc-p29-nested.md` hard-linked to one file | 16 | 3 | `/bb-p29-nested` |
| Separate files with the same names and text | 17 | 4 | `/cc-p29-nested` |
| A command under `zreal`, junctions `a/deep` and `balias` to that folder, and a hard link to the same file at the root | 16 | 3 | `/a:deep:p29-nested` |

With `ac43990`, the 101 junctions hid every command and two junctions showed both names. Evidence `48d6694d-f906-4064-a9a4-418f88060eaa` records those failures alongside the reference. Evidence `099f6270-b51b-46ca-b54e-999e9e2ba73a` covers 101,000 separate text files. Evidence `a88547e7-8b2b-46ed-8f6a-c98a8f3e1284` distinguishes hard links from equal content. The six paired checks on `be4ef7c` are in `e424d69f-b421-4825-8b19-87bf455c41db`. The menu names, contributed counts, command tags and expanded bodies agreed.

The [file adapter tests](../../../src/adapters/output/files.rs) also cover removal of the first junction, lookup of hidden names, an ancestor cycle, and a shorter path that leaves enough depth for a descendant. A separate test checks the agent folder limit. All 31 file, command, watcher and catalog checks passed. The Windows identity check uses the volume and file index. The underlying `winapi-util` dependency was already in the lockfile. If file identity is unavailable, the scan retains the separate paths. Different volumes, unavailable identities, other operating systems, mixed-case alias ordering, a comparator maximum and 101,000 actual Markdown prompts were outside this measurement.
