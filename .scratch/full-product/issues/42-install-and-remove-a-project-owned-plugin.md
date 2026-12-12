# P28: Install and remove a project-owned plugin

ID: P28

Status: ready-for-agent

Milestone: M5

Families: F10

Seams: S5

Requires gates: D0, M3, M4

Predecessors: none

Clearance: recorded

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md). Wave 10 cleared four entries in part, each in the scope its clearance names ([P28.json](../clearances/P28.json): a directory marketplace's add and a project- or user-scope install, as file effects through the CLI forms; [P28-plugin-dir.json](../clearances/P28-plugin-dir.json): `--plugin-dir` in print mode and in the 120x40 menu; [P28-enabled-plugins-and-panel.json](../clearances/P28-enabled-plugins-and-panel.json): `enabledPlugins` in the user, project and local settings; [P28-untrusted-print.json](../clearances/P28-untrusted-print.json): ADR 0052's withheld plugin hooks and servers in print mode). Still blocked by the open built-in plugin catalog (register, F10): the `/plugin` panel's offline rows and the interactive install, disable, enable and uninstall screens. Integration is pending with the owner.

## Delivery

- [ ] Per lifecycle operation, validate provenance/compatibility, discover without execution, enable and remove in an isolated registry. Invalid manifests and failed updates leave unrelated commands usable.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.
- [ ] In print mode, run nothing that only an untrusted Workspace's own files enable ([ADR 0052](../../../docs/adr/0052-do-not-run-untrusted-hooks-or-project-servers-in-print-mode.md), D54). A plugin that those files enable contributes no hook and starts no server there, with a stderr notice in the ADR's form.
- [ ] With `enabledPlugins` `{"c10-plugin@inline": true}` in the user, project or local settings, write `plugins/installed_plugins.json` as the comparator does: `{\n  "version": 2,\n  "plugins": {}\n}`, 35 bytes, no final LF. Ryuzi writes nothing (evidence 3a2172c6-cf68-430e-8e6c-5dffecfee5b8).
- [ ] When the local settings file enables a user-installed plugin, add the local-scope record the comparator adds to `installed_plugins.json`: `{scope "local", installPath, version, installedAt, lastUpdated, projectPath}` (evidence 3a2172c6-cf68-430e-8e6c-5dffecfee5b8).
- [ ] Read a `--plugin-dir` folder named `*.zip` as the comparator does (it reads it as an archive: `Failed to load plugin: EISDIR: illegal operation on a directory, read`), and check the manifest's schema (a control character in the name: `has an invalid manifest file … Validation errors: name: …`, and no plugin). Evidence 2d8470be-a9e6-41ba-8299-52f8784963d2, batch A, cases a77 and a84.

Contract tracks: [C10](10-characterize-extension-lifecycle.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M3, M4.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-09, owner rulings under delegation: [ADR 0046](../../../docs/adr/0046-keep-the-comparators-extension-vocabulary-under-ryuzis-names.md) (D44) fixes the plugin and marketplace vocabulary. Manifests and marketplace files keep the comparator's schema and naming under `.ryuzi-plugin/` and Ryuzi's profile. `/plugin` contacts no vendor-hosted marketplace and installs no official one, and a marketplace the user adds is fetched when the comparator would fetch it.
- 2026-12-12, owner rulings under delegation: D54 stays open with the owner ([delivery map](../../../plans/README.md)). It concerns an untrusted project's hooks and `.mcp.json` servers in print mode.
  - [ADR 0037](../../../docs/adr/0037-keep-protocol-keys-and-substitute-product-values.md) rules the `.mcp.json` half, and the owner has been asked whether it stands together with the hooks half.
  - Until the owner answers, nothing delivers an untrusted Workspace's project or local hooks, or its `.mcp.json` servers, in print mode. A project-owned plugin's hooks and servers delivered before then run only where the Workspace is trusted, and the clearance lists the untrusted print case as not delivered, pending D54.
- 2026-12-12, owner ruling given by the owner in person: D54 is settled by [ADR 0052](../../../docs/adr/0052-do-not-run-untrusted-hooks-or-project-servers-in-print-mode.md). In print mode Ryuzi runs nothing that an untrusted Workspace's own files declare. The comment above that calls D54 open is superseded, and the last Delivery item carries the plugin case.
- 2026-12-12, wave 10 (branch `p28/w10-p28-plugin-lifecycle`), differential in evidence 8460b317-c0a0-413d-bac5-98d350b3115f. The comparator and Ryuzi matched on these:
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
