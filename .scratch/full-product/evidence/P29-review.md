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
- Markdown walks examine up to 100,000 directory entries per root, using the existing file-walk limit. Linked branches share that limit. The Windows junction check verifies that small walks still find both named links and that traversing one link consumes the budget available to the next.
- A refused selection whose name now resolves to another entry asks the user to select it again. The transfer and restored draft checks still require successful validation before sending anything. The disabled-plugin test verifies the typed alias and masked arguments with a fixture profile passed to the worker.
- Focused unit checks cover precedence before reload counts, whole and positional substitutions, quoted words, and the unused-argument suffix. The idle conhost check now watches for an early match throughout the negative observation window.

The recheck passed 52 composer, 94 shell, 9 command and watcher, 4 file adapter, and 15 command catalog tests. The recheck used an isolated test root and profile. It did not repeat comparator measurements. The standalone skills panel and print invocation remain outside this P29 entry.
