# P28: Install and remove a project-owned plugin

ID: P28

Status: ready-for-agent

Milestone: M5

Families: F10

Seams: S5

Requires gates: D0, M3, M4

Predecessors: none

Clearance: recorded

Integrated: pending. Wave 10's four clearances (P28, P28-enabled-plugins-and-panel, P28-plugin-dir, P28-untrusted-print) have their code and records on `main` since 47e3d056818b57d1cbc77e238a1aadf62dd8ec42, compared in the re-pass recorded by `2d93ae9`; they stay pending with the open items of the integration comment of 2026-12-13 below.

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). Wave 10 cleared four entries in part, each in the scope its clearance names ([P28.json](../clearances/P28.json): a directory marketplace's add and a project- or user-scope install, as file effects through the CLI forms; [P28-plugin-dir.json](../clearances/P28-plugin-dir.json): `--plugin-dir` in print mode and in the 120x40 menu; [P28-enabled-plugins-and-panel.json](../clearances/P28-enabled-plugins-and-panel.json): `enabledPlugins` in the user, project and local settings; [P28-untrusted-print.json](../clearances/P28-untrusted-print.json): ADR 0052's withheld plugin hooks and servers in print mode). `b3b3c10` delivers the read-only `/plugin` panel's offline rows. The built-in plugin catalog and interactive install, disable, enable and uninstall screens stay open. Integration is pending with the owner.

## Delivery

- [ ] Per lifecycle operation, validate provenance/compatibility, discover without execution, enable and remove in an isolated registry. Invalid manifests and failed updates leave unrelated commands usable.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.
- [x] In print mode, run nothing that only an untrusted Workspace's own files enable ([ADR 0052](../../../docs/adr/0052-do-not-run-untrusted-hooks-or-project-servers-in-print-mode.md), D54). A plugin that those files enable contributes no hook and starts no server there, with a stderr notice in the ADR's form.
- [ ] With `enabledPlugins` `{"c10-plugin@inline": true}` in the user, project or local settings, write `plugins/installed_plugins.json` as the comparator does: `{\n  "version": 2,\n  "plugins": {}\n}`, 35 bytes, no final LF. Ryuzi writes nothing (evidence 3a2172c6-cf68-430e-8e6c-5dffecfee5b8).
- [ ] When the local settings file enables a user-installed plugin, add the local-scope record the comparator adds to `installed_plugins.json`: `{scope "local", installPath, version, installedAt, lastUpdated, projectPath}` (evidence 3a2172c6-cf68-430e-8e6c-5dffecfee5b8).
- [ ] Read a `--plugin-dir` folder named `*.zip` as the comparator does (it reads it as an archive: `Failed to load plugin: EISDIR: illegal operation on a directory, read`), and check the manifest's schema (a control character in the name: `has an invalid manifest file … Validation errors: name: …`, and no plugin). Evidence 2d8470be-a9e6-41ba-8299-52f8784963d2, batch A, cases a77 and a84.
- [ ] In an untrusted Workspace, when both the user's and the project's file hold `enabledPlugins` true for a user-installed plugin, add the project-scope record the comparator adds to `installed_plugins.json`: `{scope "project", installPath, version, installedAt, lastUpdated, projectPath}`. With only the project's true it adds none. Ryuzi adds none in either case (evidence 50908b2a-9545-411e-b2ae-6ede57ebf654, observation c', case u-user-true-project).
- [ ] When an install is refused for its marketplace entry or its entry folder, write what the comparator writes. It writes `"enabledPlugins": {}` to the scope's settings file: the project's file at project scope. In a file it reads through its schema the key takes the schema's place, so it comes before `extraKnownMarketplaces`; in another file it comes last. It also makes an empty `plugins/cache/`, except for an entry it refuses as outside. Ryuzi writes nothing.
  - The refusals: an entry without a source, a source that does not start with './', a bare name without `metadata.pluginRoot`, a './' path it refuses as outside, an entry folder that is missing, and one that is a file.
  - Evidence 658ce079-33e2-4c9d-bda6-35eca8539af4: c36, d01, d02, d03. Evidence 23f61f70-2f68-4074-b55f-cbc682e4957f: e28, e29, e31 to e33, f04, f08. Evidence 1f29efce-6959-4b90-8109-ce8517823f23: g01 to g05, g23 to g26. Evidence 279236bc-257f-432e-a0f3-07717c4baded: h02 to h05, h07.
- [x] Refuse an entry path with a part of only dots and spaces that starts with a dot, even one that stays inside. Evidence 23f61f70-2f68-4074-b55f-cbc682e4957f: e28, f04. Fixed in 0bacde0. In evidence 1f29efce-6959-4b90-8109-ce8517823f23 they are equal except for the refused install's writes above. Only '.', '..' and '...' were measured; a part with a space is a static reading and stays unverified in P28.json.
- [x] Read the entry path `./plugins\c10-plugin` as the comparator does: it installs (e30). Fixed in 0bacde0, and equal in evidence 1f29efce-6959-4b90-8109-ce8517823f23.
- [x] Refuse an entry folder that is missing with 'Source path does not exist: {path}', and one that is a file with "ENOTDIR: not a directory, scandir '{path}'". Evidence 23f61f70-2f68-4074-b55f-cbc682e4957f: e32, f08. Fixed in 0bacde0. In evidence 1f29efce-6959-4b90-8109-ce8517823f23 stdout, stderr and the exit status are equal, and only the refused install's writes above differ.
- [x] When `marketplace add` or `install` writes a settings file the comparator reads through its schema, put its keys in the schema's order, so that an add puts `enabledPlugins` first. Evidence 23f61f70-2f68-4074-b55f-cbc682e4957f: f01, e38. Fixed in 0bacde0 for the top level, and equal in evidence 1f29efce-6959-4b90-8109-ce8517823f23 and 279236bc-257f-432e-a0f3-07717c4baded (h11, h12). A repeated add, where Ryuzi writes nothing, is the open item below.
- [x] At a repeated `plugin marketplace add` ('already on disk'), rewrite user settings whose top-level keys are not in the schema's order, as the comparator does. It writes h13's file (extraKnownMarketplaces, then enabledPlugins) with `enabledPlugins` first, and i03's (theme, then extraKnownMarketplaces) with extraKnownMarketplaces before theme. Ryuzi leaves the file unchanged. stdout, stderr and the exit status are equal. A repeated install rewrites nothing in either product (i04). Evidence 279236bc-257f-432e-a0f3-07717c4baded: h13 (repeated in the rerun of group h, h2) and i03. Still so on `main` at `71ff09e` (evidence ea192ac4-b708-4f3f-be1f-f2f70ad27559). Fixed on 2026-12-14: a repeated add declares the marketplace in the user settings again, which orders the keys, and leaves `known_marketplaces.json` alone (tests `repeated_marketplace_add_orders_settings_after_an_install` and `repeated_marketplace_add_orders_settings_with_a_theme`). Compared again on `250ef3f` (evidence ea192ac4-b708-4f3f-be1f-f2f70ad27559, `recheck-250ef3f`): h13, i03, i04 and the other repeated adds (b17, n07) are equal, output, exit status and every file, and `known_marketplaces.json` is unchanged byte for byte by the repeated add in both programs. A repeated add over user settings that are not JSON (k01, measured in that recheck) is refused alike: `× Failed to add marketplace: Invalid JSON syntax in settings file at {profile}\settings.json` on stderr, exit 1, nothing written.
- [x] Keep a manifest version of only spaces as the version, as the comparator does. It records `"  "` and copies the plugin to `plugins/cache/{market}/{plugin}/--/`; only `""` counts as none (i01; g11 of 1f29efce-6959-4b90-8109-ce8517823f23). Ryuzi counts it as none, records the entry's version (h09: 0.0.4) or 'unknown' (i02), and copies to that folder. 0bacde0 introduced this with its `trim()` filter in `install()`. stdout, stderr and the exit status are equal. Evidence 279236bc-257f-432e-a0f3-07717c4baded: h09 (repeated in the rerun of group h, h2) and i02. Still so on `main` at `71ff09e`, and the same for a version that is one tab: the comparator records the tab and copies to `…/{plugin}/-/`, Ryuzi records 'unknown' and copies to `unknown/` (evidence ea192ac4-b708-4f3f-be1f-f2f70ad27559, case j02). The rule is any version that is not empty, not only spaces. Fixed on 2026-12-14: only an empty manifest version counts as none (two cases added to `an_install_copies_the_plugin_inside_the_cache`). Compared again on `250ef3f` (evidence ea192ac4-b708-4f3f-be1f-f2f70ad27559, `recheck-250ef3f`): h09, i02, j02 and j01 are equal, and so are the empty versions (i01, g11, g14).
- [x] End a repeated install's line with "; `ryuzi plugin update {key}[ --scope project]` re-records its version, {recorded} to {version}" when the version changed. Evidence 23f61f70-2f68-4074-b55f-cbc682e4957f: f02, e38. Fixed in 0bacde0, and equal in evidence 1f29efce-6959-4b90-8109-ce8517823f23 (g12 to g14, g19).
- [ ] Order the nested objects of a settings file the comparator reads through its schema, as it does. Examples: `permissions` `{deny, allow}` is written `{allow, deny}`, and a marketplace's source `{path, source}` is written `{source, path}`. Ryuzi orders the top level only (evidence 1f29efce-6959-4b90-8109-ce8517823f23: g16, g20).
- [ ] When a plugin form changes a settings file, warn about any member that does not load, as the comparator does. In g18 it says 'its "model" is not valid'. Ryuzi warns only about `enabledPlugins` (evidence 1f29efce-6959-4b90-8109-ce8517823f23, g18). Like the comparator, it keeps the order of a file whose `model`, `extraKnownMarketplaces` or `enabledPlugins` does not load; a file the schema refuses for another member it reorders as if it loads, which P28.json lists as unverified.
- [ ] Deliver the forms that the refusals' advice and the repeated install's version-change suffix name: `ryuzi plugin marketplace update {market}`, `ryuzi plugin update {key}`, `ryuzi plugin disable`, and the `/plugin` panel's Marketplaces tab. Until then the advice keeps the comparator's words with Ryuzi's names ([P28.json](../clearances/P28.json)), and the forms it names answer 'unsupported invocation'.
- [ ] Register a plugin's commands and skills in print mode: init's slash_commands and skills, and the request's skill listing ('The following skills are available for use with the Skill tool:'). They stay empty under P08's rule until print mode runs commands and skills, which no ticket builds yet ([P28-plugin-dir.json](../clearances/P28-plugin-dir.json)).

Contract tracks: [C10](10-characterize-extension-lifecycle.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M3, M4.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-09, owner rulings under delegation: [ADR 0046](../../../docs/adr/0046-keep-the-comparators-extension-vocabulary-under-ryuzis-names.md) (D44) fixes the plugin and marketplace vocabulary. Manifests and marketplace files keep the comparator's schema and naming under `.ryuzi-plugin/` and Ryuzi's profile. `/plugin` contacts no vendor-hosted marketplace and installs no official one, and a marketplace the user adds is fetched when the comparator would fetch it.
- 2026-12-12, owner rulings under delegation: D54 stays open with the owner ([delivery map](../../../plans/README.md)). It concerns an untrusted project's hooks and `.mcp.json` servers in print mode.
  - [ADR 0037](../../../docs/adr/0037-keep-protocol-keys-and-substitute-product-values.md) rules the `.mcp.json` half, and the owner has been asked whether it stands together with the hooks half.
  - Until the owner answers, nothing delivers an untrusted Workspace's project or local hooks, or its `.mcp.json` servers, in print mode. A project-owned plugin's hooks and servers delivered before then run only where the Workspace is trusted, and the clearance lists the untrusted print case as not delivered, pending D54.
- 2026-12-12, owner ruling given by the owner in person: D54 is settled by [ADR 0052](../../../docs/adr/0052-do-not-run-untrusted-hooks-or-project-servers-in-print-mode.md). In print mode Ryuzi runs nothing that an untrusted Workspace's own files declare. The comment above that calls D54 open is superseded, and the last Delivery item carries the plugin case.
- 2026-12-12, wave 10 (branch `p28/w10-p28-plugin-lifecycle`), differential in evidence 8460b317-c0a0-413d-bac5-98d350b3115f, against b5bb63d. The comparator and Ryuzi matched on these:
  - both `plugin` CLI forms' lines, √ and ✔;
  - the user and project settings, `known_marketplaces.json` and `installed_plugins.json` byte for byte, the cache copy and `marketplaces/`;
  - system/init's plugins and plugin_errors for `--plugin-dir` and for an installed plugin, whose path is the marketplace's source folder;
  - `enabledPlugins` false in the user and project files.

  One difference was found and fixed. The comparator makes `plugins/data/{name}-{source}/` only when a hook of the plugin runs, so loading writes nothing and the folder is left to P30.

  Not delivered, each with its reason in the clearances:
  - the interactive `/plugin` screens, because the built-in plugin catalog is open;
  - disable, enable and uninstall, which have no characterized entry point outside those screens;
  - init's slash_commands and skills and the request's skill listing, kept empty under P08's rule until print mode runs commands and skills;
  - running hooks and servers, which belong to P30 and P31;
  - the comparator's pluginUsage entry in its state file.

  The ADR 0052 plugin notice is a deliberate difference and has no comparator counterpart.
- 2026-12-13, wave 10 fix (branch `p28/w10-p28-plugin-lifecycle`). The checks of bfbe422 failed. The parity check is evidence 3a2172c6-cf68-430e-8e6c-5dffecfee5b8; the standards and spec reviews have no evidence ID.
  - The parse-error detail differed from the comparator for 7 of 12 manifests.
  - install() built the cache path from an unchecked version and marketplace name.
  - update() overwrote an installed_plugins.json or known_marketplaces.json that it could not read.
  - ADR 0052's "only" rule was not applied: a plugin enabled in both the user and the project file was withheld.
  - The clearances relied on observations of 8460b317-c0a0-413d-bac5-98d350b3115f that no fixture holds.

  Fixed in be335f1:
  - The detail now follows JavaScriptCore's JSON.parse (`src/domain/plugin/json.rs`), and the message passes through the comparator's display rule. The differential is evidence 2d8470be-a9e6-41ba-8299-52f8784963d2, batch A: 84 manifests, two comparator runs that agreed, and run 3 against be335f1. Ryuzi matched 82, with the product names normalized. The two cases that differ are not delivered, and are queued above: a `*.zip` folder and a schema error.
  - install() names the cache folder as the comparator does and refuses a target outside `plugins/cache`. It checks everything before it writes, and replaces a stale copy whole. Test cases cover a hostile version and a `+` version.
  - An unreadable installed_plugins.json is now kept as a `.kept` file before it is written anew. An unreadable known_marketplaces.json refuses the command and stays as it is.
  - The forms print the comparator's reasons, with Ryuzi's names.
  - Differential: 2d8470be-a9e6-41ba-8299-52f8784963d2, batch B, run 3 against be335f1. Ryuzi matched all 32 steps of both comparator runs: output, exit status, files and trees.
  - ADR 0052: a plugin is now withheld only when no value in the user's file enables it, with a test for a user true together with a project or local true.
  - Minor:
    - the loading rule moved to the domain;
    - load() reads each file once;
    - LOCAL_FILE moved to settings.rs;
    - withheld() lost its trusted parameter;
    - main.rs and cli.rs no longer call print_trust or dirs_only twice;
    - the long doc lines were wrapped.

  Checks on be335f1, all passing:
  - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings`;
  - `cargo test --locked`: 681 passed, 112 ignored;
  - `cargo test --test terminal_plugins -- --ignored`.

  Queued:
  - observations a and b of 3a2172c6-cf68-430e-8e6c-5dffecfee5b8, as Delivery items above;
  - the observations of 8460b317-c0a0-413d-bac5-98d350b3115f, 3a2172c6-cf68-430e-8e6c-5dffecfee5b8 and 2d8470be-a9e6-41ba-8299-52f8784963d2 that no fixture holds, as Measurement items in C10.
- 2026-12-13, wave 10 fix, round 2 (branch `p28/w10-p28-plugin-lifecycle`). The checks of d75e7a5 failed. The parity check is evidence 50908b2a-9545-411e-b2ae-6ede57ebf654, against d75e7a5; the standards and spec reviews have no evidence ID.
  - Parity, P28.json: a version character beyond U+FFFF gave one '-' in the cache folder where the comparator gives one per UTF-16 unit (n02). Ryuzi added marketplaces whose names the comparator's schema refuses (n03, n13, n14), installed an entry whose name has a space (n15), and gave the other not-found advice for a marketplace name with a space (n16).
  - Parity, P28-plugin-dir.json: an `enabledPlugins` false in the user's file did not hide an invalid `--plugin-dir` manifest's plugin_errors entry (dir-invalid-off, dio-repeat, dio-folder-key).
  - Standards: the invalid-manifest test depended on the test root's letters and length. Minor: a link cycle in a plugin folder, settings members of other types, the load fallback to the cache copy, a link test that skipped itself, and layering (the cache path, `Refusal` and SHA-256).
  - Spec: the enabledPlugins fixture's `--include-hook-events` was not narrowed out. Minor: P28-plugin-dir.json did not say it is partial; two gaps had no Delivery item; some untested conditions were not stated; the 8460b317 comment did not name its commit.

  Fixed in 23d073c:
  - The marketplace manifest passes the comparator's schema, with its issues in its order and words. The name rules, the vendor's own names, plugin-id parts, inherited names and plain folder names refuse an add. An entry whose name the schema refuses is left out. An entry's source must be a './' path that stays inside the marketplace, or a bare name under `metadata.pluginRoot`.
  - The operand is read as the comparator reads it: `@inline`, `@skills-dir` and `@synced` refuse; without '@' the first marketplace added that offers the plugin is used; the not-found advice follows the marketplace's name.
  - The cache folder counts UTF-16 units.
  - The forms change a settings file as the comparator does (an array is kept and warned about, another value starts anew, `enabledPlugins` and `extraKnownMarketplaces` of other types), and the add writes `known_marketplaces.json` first and repoints a name added from another folder.
  - An `enabledPlugins` false hides a `--plugin-dir` failure by the folder's key and the file that holds it, and a missing folder is `path-not-found`.
  - The copy refuses a link to a folder it is copying, and its tests use a junction; the loader falls back to the cache copy when the marketplace's folder is gone; the domain returns the cache folder's names; `Refusal` is the adapter's; SHA-256 is its own module.
  - The invalid-manifest test compares the measured words around the run path.

  Records in this commit: `--include-hook-events` is narrowed out to P30, whose ticket carries it; P28-plugin-dir.json says it is partial; the gaps have Delivery items above; the clearances state what groups b, c, d, q and p measured and what stays unverified.

  Differential: evidence 658ce079-33e2-4c9d-bda6-35eca8539af4, against 23d073c (one comparator run per case).
  - Group b (batch B and the parity check's n01-n16): 33 of 33 equal.
  - Group c: 55 of 56 equal. Group d: 23 of 26 equal. The four that differ (c36, d01, d02, d03) are the entry refusals' settings member and cache folder, queued above.
  - Group q (`--plugin-dir` failures and `enabledPlugins` false, a missing folder, a project-scope install and its launch): 14 of 14 equal on the raw bytes.
  - Group p (the parity check's print cases): 22 of 31 equal. The other 9 differ only in observations a, b and c', in ADR 0052's notice, and in the comparator running the plugin's hook (P30's).

  Checks on 23d073c:
  - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings`;
  - `cargo test --locked --no-fail-fast`: 703 tests and 112 ignored. The first full run, on the working tree that became 23d073c, passed all 703. The run on 23d073c itself passed 701; the 2 that failed passed when each was rerun alone, and neither touches this change: `a_persistent_401_counts_down_each_wait_and_ends_with_the_invalid_key_row`, whose frame was one state early, and `print_temporary_root_without_temp_or_tmp_is_temp_in_systemroot_then_windir`, which found a session `.lock` file beside the journal;
  - `cargo test --locked --test terminal_plugins -- --ignored`: 1 passed.

  Queued:
  - observation c' of 50908b2a-9545-411e-b2ae-6ede57ebf654, the entry refusals' writes, the forms the advice names, and print-mode registration of commands and skills, as Delivery items above;
  - `--include-hook-events`, as a Delivery item in P30's ticket;
  - groups c, d and q of 658ce079-33e2-4c9d-bda6-35eca8539af4, observation c', and the vendor-directory CONNECT of an operand without '@', as Measurement items in C10.
- 2026-12-13, wave 10 fix, round 3 (branch `p28/w10-p28-plugin-lifecycle`). The parity check of ce78b77 failed. Its evidence is 23f61f70-2f68-4074-b55f-cbc682e4957f, and P28.json differed in five classes. P28-plugin-dir.json, P28-enabled-plugins-and-panel.json and P28-untrusted-print.json matched.
  1. Entry paths with a '..' or '.' part that stay inside: e28, f04.
  2. The entry path `./plugins\c10-plugin`: e30.
  3. "Source path does not exist: {path}" (e32) and "ENOTDIR: not a directory, scandir '{path}'" (f08).
  4. `marketplace add` rewrites the user settings with `enabledPlugins` first: f01, e38.
  5. The repeated install's version-change suffix: f02, e38.

  First, the comparator alone ran group g of evidence 1f29efce-6959-4b90-8109-ce8517823f23 (25 cases) to settle the rules behind each class. A static reading of the bundled schema gave its top-level key order.

  Fixed in 0bacde0. The test files are tests/plugins.rs and the unit tests of `market.rs`, `cli/plugin.rs` and `settings.rs`.
  - An entry path is read as the comparator reads it. Every separator after its leading dot is dropped. '\' separates its parts. Doubled separators count as one, and a final separator is kept. A drive, or a part of only dots and spaces that starts with a dot, refuses it, even when the path stays inside.
  - An entry folder that is missing, or that is a file, refuses the install with the comparator's words. The check runs after the repeated-install and settings checks.
  - A plugin form first puts the top-level keys of a settings file the comparator reads through its schema in the schema's order. Keys it adds come last.
  - A repeated install names `ryuzi plugin update {key}[ --scope project]` when the version it recorded and the plugin's version differ. That version is the manifest's, unless blank; otherwise the entry's.

  Red: on ce78b77's source, the five new and extended tests of tests/plugins.rs failed for these reasons (that evidence's logs/red.log).

  Differential: evidence 1f29efce-6959-4b90-8109-ce8517823f23, against 0bacde0. Equal cases per group:
  - b: 33 of 33;
  - c: 55 of 56;
  - d: 23 of 26;
  - e: 35 of 40;
  - f: 6 of 8;
  - g: 13 of 25;
  - q: 12 of 14 on the raw bytes.

  All of e30, e38, f01 and f02 are now equal. e28, e32, f04 and f08 have equal stdout, stderr and exit status, and like c36 and d01 to d03 they differ only in the refused install's writes. The remaining g cases differ in the items queued above: the refused install's writes, the nested key order (g16, g20) and the warning about another settings member (g18). Group p's 30 cases differ only as before. Groups a, r and t were not rerun, because the `--plugin-dir` path did not change.

  Checks on the tree that became 0bacde0:
  - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings`;
  - `cargo test --locked --no-fail-fast`: 711 passed, 0 failed, 112 ignored;
  - the ignored suites terminal_plugins (1), print (1) and stream_json (2): all passed.

  Queued:
  - as Delivery items above: the refused install's writes (now including e28 to e33, f04, f08 and the project-scope file), the nested key order, and the warning about another settings member;
  - as Measurement items in C10: the five classes' rules and group g.

  Unverified, and stated in P28.json:
  - a plugin without a version in a git checkout (a static reading says the comparator records a 12-digit commit);
  - versions with control characters;
  - a repeated install whose entry folder is gone;
  - settings files the schema refuses for other members.
- 2026-12-13, wave 10 close (branch `p28/w10-p28-plugin-lifecycle`), under the owner's ruling of 2026-12-13: a branch whose remaining differences its records state is merged. No product code or test changed in this step.
  - The parity check of 10cf7d8 (evidence 279236bc-257f-432e-a0f3-07717c4baded) found the five round-2 classes fixed. It found P28.json still differing in two classes that no record stated. Each class repeated in the rerun of group h (h2), and in each case stdout, stderr and the exit status are equal:
    - a manifest version of only spaces (h09, i02): the comparator keeps it as the version, Ryuzi counts it as none;
    - a repeated `plugin marketplace add` over user settings not in the schema's order (h13, i03): the comparator rewrites the file in the schema's order, Ryuzi leaves it unchanged.
  - Both are now narrowed out in P28.json and are open Delivery items above. The checked item for the schema's order is narrowed to the add and install that write, and C10 queues both rules as Measurement items.
  - The same check matched P28-plugin-dir.json (group q, 14 of 14 on the raw bytes), P28-enabled-plugins-and-panel.json (group p, 20 of 30 equal on every compared key, the rest only in the narrowed observations) and P28-untrusted-print.json (group p). Its regression guard passed: `cargo test --locked --no-fail-fast` 711 passed, 0 failed, 112 ignored, and the ignored suites terminal_plugins, print, stream_json, openai, terminal_discovery and terminal_composer.
  - The standards and spec reviews of 10cf7d8 (no evidence ID) approved with no blocking finding. Their minor findings:
    - Spec, applied to the records here: the `ryuzi plugin update` form that the version-change suffix names is added to the open item for the advice's forms; the g18 item's wording is narrowed; and P28.json now lists as unverified what a launch shows for an entry path ending in a separator and for a version taken from the entry, the dots-and-spaces refusal beyond '.', '..' and '...', and './C:' without a separator. The whitespace-only version is the parity class above.
  - Open for the next wave:
    - [ ] `src/adapters/output/settings.rs`: `SCHEMA_ORDER` holds the 203 top-level keys from a static reading of the comparator's schema; only g15, g17, g22 (evidence 1f29efce-6959-4b90-8109-ce8517823f23), h11 and h12 (evidence 279236bc-257f-432e-a0f3-07717c4baded) measure it. When C10 characterizes the order, move it into a fixture or test data (standards review of 10cf7d8, minor).
    - [ ] `src/adapters/output/plugins.rs`: file-system failures in `add_marketplace` and `install` show only the OS error text, without the file or folder that failed (`Refusal::Io`, `no_profile()`). A failing file system stays unverified in P28.json (standards review of 10cf7d8, minor).
    - [ ] `src/adapters/output/plugins.rs`: an entry folder that is a link or junction inside the marketplace pointing outside it is followed, and its target is copied into `plugins/cache`; the comparator's refusal words name link-traversing entries as outside. Unmeasured; P28.json lists it as unverified and C10 queues it (standards review of 10cf7d8, minor).
  - Checks on the tree that became this commit (records only on top of 10cf7d8), with RYUZI_TEST_ROOT, TEMP and TMP under the probe root:
    - `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` passed.
    - `cargo test --locked --no-fail-fast`, with Git for Windows on PATH and build.rs rerun: 709 passed, 2 failed, 112 ignored in 25 suites. Both failures passed when each was rerun alone, and neither reads the records. `print_default_mode_setting_decides_the_mode_as_measured` got the parallel Git Bash flake recorded on tickets 34 and 35 ('bash.exe: warning: could not find /tmp, please create!'). `esc_during_a_retry_wait_withdraws_the_turn_and_gives_back_the_prompt` drew its frame before the retry row.
    - tests/plugins.rs passed 21 of 21. The two earlier full runs passed it too. They failed only through their own conditions: the first had no git on PATH, so tests/context.rs's two git cases failed, and the second reused that build's empty commit, so cli_root's three `--version --verbose` cases failed.
- 2026-12-13, delivery record (branch `p28/w10-p28-plugin-lifecycle`; this step records, and changes no product code; the date follows the session, the task named 2026-12-12). Integration is pending with the owner; `Integrated: pending` stays.
  - Commits: implementation 0bacde078f5b69b9ab504cfc577f722fe7652d64 (code and tests; its git note holds the short form of this entry), the checked records 10cf7d8f02c54c8b79a9e74a67f51fd92d8ffa1e, and the close step's records ddaeca1fe0a4dd2606ea007c3fb2b05c4af37ea5 (records only on top of 10cf7d8). The branch's base is 83ec7f1.
  - Seam and entry: S5, P28. Checks ran on 10cf7d8, whose product code is 0bacde0's; ddaeca1 changed only the three record files.
  - Failing, then passing:
    - Evidence 1f29efce-6959-4b90-8109-ce8517823f23 (logs/red.log): on ce78b77's source, with 0bacde0's tests/plugins.rs, exactly 5 named tests failed for the expected reasons. They are `an_install_reads_a_backslash_as_a_separator`, `an_install_names_an_entry_folder_it_cannot_read`, `a_repeated_install_names_a_changed_version`, `marketplace_add_writes_the_settings_in_the_schemas_order` and `an_install_refuses_an_entry_outside_the_marketplace`; the other 16 passed. On 0bacde0 all 21 of tests/plugins.rs pass.
    - The standards review reproduced the same 5 failures from its own run (no evidence ID).
  - Parity check of 10cf7d8, evidence 279236bc-257f-432e-a0f3-07717c4baded: mismatch for P28.json, matches for the other three.
    - P28.json (the CLI forms' file effects): the five round-2 classes are fixed, and e30, e38, f01 and f02 are equal on every key. Counts: b 33/33, c 55/56, d 23/26, e 35/40, f 6/8, g 13/25; new cases h01, h06, h08, h10, h11, h12, i01 and i04 are equal on every key. Two classes are open, each with equal stdout, stderr and exit status and each repeated in the rerun h2: a whitespace-only manifest version (h09, i02) and a repeated `marketplace add` over unordered user settings (h13, i03). Both are open Delivery items above.
    - P28-plugin-dir.json: match (group q, 14/14 on the raw bytes). Groups a, r and t were not rerun: the `--plugin-dir` load path is unchanged since ce78b77, so their result in evidence 23f61f70-2f68-4074-b55f-cbc682e4957f stands.
    - P28-enabled-plugins-and-panel.json: match. Group p, 20 of 30 equal on every compared key; the other 10 differ only in the narrowed observations a, b and c'. The `/plugin` panel stays not delivered.
    - P28-untrusted-print.json: match. Ryuzi prints ADR 0052's two notice lines only in u-project, u-local and u-user-empty-project, which is the deliberate difference D54; stdout and exit status are equal. This is why the ADR 0052 Delivery item is checked. The comparator runs the plugin's hook (P30's) and notes its failed plugin MCP server in the request (P31's); Ryuzi's request is byte-equal to its baseline's.
  - Standards review of 10cf7d8 (no evidence ID): approved, no blocking finding. `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked --no-fail-fast` (711 passed, 0 failed, 112 ignored) passed in the review.
  - Spec review of 10cf7d8 (no evidence ID): approved, no blocking finding. Its four minor record findings were applied in ddaeca1.
  - Regression guard: the parity check ran `cargo test --locked --no-fail-fast` at 10cf7d8 (711 passed, 0 failed, 112 ignored) and the ignored suites terminal_plugins 1/1, print 1/1, stream_json 2/2, openai 2/2 (local Ollama), terminal_discovery 19/19 and terminal_composer 8/8, the last two under the serial lock. On the tree that became ddaeca1 the close step got 709 passed, 2 failed, 112 ignored; both failures passed alone and neither reads these records (see the close comment above).
  - Checked off here: the ADR 0052 print-mode item only, from the matching P28-untrusted-print.json comparison. The five items already checked above were checked by the close step and matched (e28, f04, e30, e32, f08, f01, e38, f02, h11, h12; stdout, stderr and exit status, and for e30, e38, f01 and f02 every key). The first two items (the generic lifecycle item and the comparison item) stay open because enable, remove and the `/plugin` screens are not delivered and the parity verdict for P28.json is mismatch.
  - What remains open, so that the owner can act from this ticket alone:
    - Delivery items above that no check matched: the refused install's writes (`"enabledPlugins": {}` and an empty `plugins/cache/`); the whitespace-only version (drop the `trim()` filter in `install()` so that only `""` counts as none); a repeated add's rewrite of unordered user settings; the nested key order (g16, g20); the warning for another settings member (g18); the forms the advice names (`ryuzi plugin marketplace update`, `ryuzi plugin update`, `ryuzi plugin disable`, the Marketplaces tab); installed_plugins.json for `@inline` and the local and project records (observations a, b, c'); `--plugin-dir` `*.zip` and the manifest schema (a77, a84); print-mode registration of commands and skills.
    - Unchecked by any run, as P28.json states: what a launch shows (`init.plugins`) for an entry path ending in a separator or spelled with `\` or doubled separators, and for a version taken from the entry; the dots-and-spaces refusal beyond '.', '..' and '...' (a static reading); './C:' without a separator; an entry folder that is a link or junction pointing outside the marketplace (Ryuzi copies its target into `plugins/cache`; the standards review's minor finding); a plugin without a version in a git checkout; versions with control characters; a repeated install whose entry folder is gone; settings files the schema refuses for other members; a failing file system. C10 queues these as Measurement items.
    - The three standards findings in the close comment above (`SCHEMA_ORDER` as a static reading, file-system refusals without the path, the junction) are open and unchecked.
    - The reverification the plan called for does not run: no check follows 10cf7d8, and no regression lane compares the merged code with the comparator.
  - Integration, for the owner: the branch's tip needs conflict resolution against main (4b7b990), in print.rs, records.rs, tui.rs, output.rs and main.rs, as the implementer reported; no merge was tried here. The owner's branch rewrite/p15-p17-p25-p29 already holds this branch at 10cf7d8, so ddaeca1's records are the only newer commits. That branch is not in main at this time.
- 2026-12-13, integration under owner delegation (wave 10): `w10/tip` (`03899ed`), which carries `p28/w10-p28-plugin-lifecycle` (code `0bacde0`/`10cf7d8`, records `162e000`) and the [wave 10 report](../waves/w10.md), was merged into `main` with `--no-ff` as `47e3d056818b57d1cbc77e238a1aadf62dd8ec42`. `main` (`71e1019`, the owner's terminal customization tickets) was first merged into the tip as `03899ed`, without conflict; the merge's tree equals `03899ed`'s. On `03899ed`, `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked --no-fail-fast` pass (bin 779 passed, 1 ignored; every integration binary ok), and so do fmt, clippy `-D warnings` and the tests of the tools packages `conpty-capture`, `mcp-peer` and `mock-provider`. The `--include-ignored` lanes did not run again on the merged code; the consolidation's run and its failures are in the wave 10 report.
  - Not integrated as verified: the four wave 10 clearances stay pending in the Integrated line, and no Delivery box changes. No parity check or regression lane ran on the merged code.
  - Parity `279236bc-257f-432e-a0f3-07717c4baded` at `10cf7d8` (code unchanged since): P28.json mismatched (h09/i02, a space-only version; h13/i03, key order; Delivery items above); P28-enabled-plugins-and-panel, P28-plugin-dir and P28-untrusted-print matched. Compare all four on the merged `main` after fixing P28.json's two differences.
  - Not delivered: the enable, remove and `/plugin` screens.
  - Kept for the owner (wave 10 report, finding 4): this branch added an unchecked Delivery item to ticket 24 (P10, a flaky retry test; `ce78b77`) and one to ticket 44 (P30, `--include-hook-events`; `7365301`). Both tickets are the owner's; they keep or drop the items.
  - The owner's branch `rewrite/p15-p17-p25-p29` holds this branch at `10cf7d8`, without `ddaeca1` and `162e000`, which `main` now has.
- 2026-12-14, parity re-pass on `main` at `71ff09e` (orchestrator under owner delegation; evidence `ea192ac4-b708-4f3f-be1f-f2f70ad27559`). It ran Ryuzi through the earlier drivers against 399 reused captures of the comparator (groups b to i, p and q of `279236bc-257f-432e-a0f3-07717c4baded`, groups a, r and t of `23f61f70-2f68-4074-b55f-cbc682e4957f`, two panel launches of `ed9ad429`) and ran the comparator for two added cases. The comparator's hash was checked before and after, and the refusing proxy saw no connection.
  - Result: the equal counts are those of the earlier runs (b 33 of 33, c 55 of 56, d 23 of 26, e 35 of 40, f 6 of 8, g 13 of 25, h 6 of 13, i 2 of 4, q 14 of 14, p 20 of 30, a 149 of 151, r 14 of 14), and the compare reports of b to i are row for row those of `279236bc`. Every difference is one the records state: the two open Delivery items above (h09 and i02; h13 and i03), the comparator's `"enabledPlugins": {}` and empty cache folder on a refused install, its nested key order, its 'model' warning, the `*.zip` folder and manifest schema cases of `--plugin-dir`, its `installed_plugins.json` and scope records, and plugin hooks, which Ryuzi does not run yet.
  - New, in the rule of the open version item: a manifest version that is one tab (case j02, added). See that item.
  - An untrusted project in print mode: in the three cases where only ADR 0052 applies the comparator runs the plugin's hook with an empty stderr, and Ryuzi prints its two notices and runs nothing, as decided.
  - At `71ff09e`, after `/plugin` and Enter the comparator opens its panel (Discover, Installed, Built-in, Marketplaces, Errors). Ryuzi's menu offers `/plugin`, but Enter does nothing and leaves the text in the composer, so a prompt typed next is appended to it and answered as an unknown command.
  - Not run: the panel's cut path cell for cell (the run paths differ in length); request bodies against the comparator anew.
  - Seen outside this ticket: after an interactive run Ryuzi's profile file holds a `host` member with the machine's host name (redacted in the evidence).
- 2026-12-14, recheck of the two fixed Delivery items on `250ef3f` (orchestrator under owner delegation; evidence `ea192ac4-b708-4f3f-be1f-f2f70ad27559`, folder `recheck-250ef3f`). Ryuzi ran groups b, g, h, i and j again against the saved captures of the comparator, and one new case, k01, ran on both programs.
  - Equal now: the whitespace versions (h09, i02, j02), the repeated adds (h13, i03, b17, n07) and k01. Equal as before: j01, the empty versions, the repeated installs and a first add over settings that hold a theme. Group totals: b 33 of 33, i 4 of 4, j 2 of 2, k 1 of 1, h 8 of 13 (was 6), g 13 of 25 (unchanged).
  - Still different, as recorded and not touched by these fixes: on a refused install the comparator writes `"enabledPlugins": {}` (h02 to h05, h07, g01 to g05, g23 to g26); it orders nested settings objects where Ryuzi orders the top level only (g16, g20); it warns that a `model` is not valid (g18).
  - Not run again: groups a, c, d, e, f, p, q and r and the interactive cases, so d21 (a repeated add with a trailing separator) and the repeated adds of e and f are not compared on this code.
- 2026-12-14, the offline capture of the comparator's `/plugin` panel (branch `fix/small-parity`; evidence `4f6d4244-58bb-4f89-8879-73d36f3bbe7c`, scenarios g1 to g6 at 120x40, no plugin and no marketplace configured, the built-in directory out of reach on loopback).
  - Enter on `/plugin` replaces the composer and footer by a panel at the foot of the screen: a row of `▔` across the width, `  Plugins  Discover   Installed   Built-in   Marketplaces   Errors` (title bold; the open tab bold with a space on each side, black on the accent color on Discover, where nothing below takes the focus, and in inverse on Installed and Built-in), a blank row, the tab's rows, a blank row, and a gray hint row on row 39. Its height follows the tab (the rule on row 30 or 31 for Discover, 32 for Installed, 14 for Built-in, 29 for Marketplaces, 30 for Errors). The transcript shows nothing of the command while the panel is open.
  - Discover, the first tab: two yellow rows `⚠ Couldn't load marketplace 'anthropic-plugin-directory': Anthropic Directory is unavailable: it could not be reached; check your network connection.`, then `Git is required to install marketplaces.` and `Install git and restart Claude Code.` without Git on PATH, or `No plugins to show until the Anthropic Directory loads.` with it; hint `←/→ to switch · Esc to close`. Down, Up and Enter change nothing there.
  - Right and Tab go to the next tab, Left and Shift+Tab to the one before, and Right on Errors comes back to Discover. Installed: `⌕ Search installed items…`, `❯ All 10 built-in plugins →`. Built-in: a search row and ten rows in five groups (Interface, Commands, What Claude sees, Skills and agents, Security), each `✔ {name}  {description}`. Marketplaces: the load error with `✘`, `❯ + Add marketplace`, `⚠ Anthropic Directory   not loaded`, `Built in`. Errors: `❯ ✘ Anthropic Directory`, the error, and a row on how to resolve it. Each tab has its own hint row.
  - Esc closes the panel from any tab: the transcript gets the one row `❯ /plugin`, the composer comes back empty, and a second Esc changes nothing. The journal gets the caveat record, the command record and `<local-command-stdout>(no content)</local-command-stdout>`, and the next prompt's request carries the three before the prompt.
  - A first delivery needs: the frame (rule, tab row, hint row per tab), the tab keys, Esc with its transcript row and three records, and Discover's empty state. Fixed text: the frame, the tab names, the hints, the search rows, `+ Add marketplace`. From state: the marketplace rows and their load errors, the Git row, the count and list of built-in plugins (the comparator's own ten, which Ryuzi does not have), installed plugins, the Errors list. Not captured: Enter on the rows of the other tabs, `/` and typing in a search row, Space and `f` on Built-in, a configured marketplace or an installed plugin, other sizes.
- 2026-12-14, bare `/plugin` opens the read-only Plugins panel. The five tabs show the offline layout, scoped installs, known marketplaces and record errors. Esc returns to the composer. The offline rows rest on `fixtures/extensions/plugin-panel-offline-120x40.json` and launch enablement on `fixtures/extensions/enabled-plugins-and-disable-all-hooks-print.json`. The comparator's populated layout is unverified. Still open are aligning panel eligibility and scope with launch and CLI install, bounding record and manifest reads and diagnostics, checking deep JSON nesting, keeping paths and raw record keys out of error rows, and making every error reachable on a small terminal.

- 2026-12-15, Load errors in the plugin panel are built: `/plugin` counts a failed `--plugin-dir` load on the Errors tab label on every tab, shows the plugin under Needs attention on Installed and shows a clipped diagnostic on Errors. The panel displays `Inventory.failures` passed by the shell from plugin loading, including corrupt manifests or missing plugins, with no manifest reread or file write by the panel. Launch 1 steps 2–7 of `fixtures/extensions/plugin-dir-120x40.json` (evidence `9375433b-0a6a-4064-828c-7fec6197e08a`) cover Discover, Installed, Built-in, Marketplaces, Errors and Esc. Interactive remeasurement uses evidence `ed9ad429-e7b5-4c3a-80ab-1296b7811a1e`. Recorded pre-existing: Esc already returned to the empty composer with the command echo. Declared difference: ADR 0046 leaves out hosted directory rows in steps 2, 5 and 6 and bundled catalog rows in steps 3–4, and the panel leaves out hints for unsupported actions. Recorded unverified: invalid-manifest screens beyond 120×40 and live comparator behavior are outside the check. Measured, not built: the comparator's invalid-manifest launch also shows hosted directory and bundled catalog rows on the corresponding tabs (launch 1 of the fixture cited above).

- 2026-12-15, Print mode's Skill catalog and listing list a `--plugin-dir` plugin's skills and commands for the Model: the valid case lists `c10-plugin:hello:` and `c10-plugin:c10-plugin-skill:` in the request's system-role skill listing, and a plugin without `.mcp.json` contributes no MCP server or deferred tool (`fixtures/extensions/plugin-dir-print.json` `expected.valid.request.systemRoleMessage`, evidence `9375433b-0a6a-4064-828c-7fec6197e08a`). The plugin init check covers both text and stream-json requests. Its stream-json `mcp_servers` array is empty. Plugin skill loads and supporting files remain outside these replays. On the comparator the directory-plugin fixture shows its prompt-submit hook running and its output reaching the request (`fixtures/extensions/plugin-dir-print.json` `expected.valid.request` and `expected.valid.hookRun`, evidence `9375433b-0a6a-4064-828c-7fec6197e08a`), the separate plugin-server fixture records a directory plugin's namespaced server, deferred tool and a failed entry (`fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json` `cases` and `expected.summary`, evidence `fedb55db-788e-410f-a822-dbdb89cd59ac`), and a tool-name collision between a project server named `plugin_x_y` and plugin `x` with server `y` is unmeasured. Plugin hook execution and plugin server startup are outside this delivery.
