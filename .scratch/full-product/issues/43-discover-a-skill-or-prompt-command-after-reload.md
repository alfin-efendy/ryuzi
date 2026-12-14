# P29: Discover a skill or prompt command after reload

ID: P29

Status: ready-for-agent

Milestone: M5

Families: F03, F10

Seams: S2, S5

Requires gates: D0, M3, M4

Predecessors: P28

Clearance: recorded

Integrated: 015fabe for the scope of [P29.json](../clearances/P29.json).

Blocked by: None for the recorded entries ([P29](../clearances/P29.json)). Other entries require separate clearance.

## Delivery

- [x] Add a fixture contribution with a colliding name and reload; compare origin, deterministic precedence and selection. A stale or disabled entry cannot still execute.
- [x] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C03](03-characterize-command-and-mention-discovery.md), [C10](10-characterize-extension-lifecycle.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P28](42-install-and-remove-a-project-owned-plugin.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-09, owner rulings under delegation: [ADR 0046](../../../docs/adr/0046-keep-the-comparators-extension-vocabulary-under-ryuzis-names.md) (D44): Ryuzi watches skill and command folders exactly as the comparator does, and `/reload-skills` reports as it does.

- 2026-12-13, implementation on `p29/reload-skills`, built on tested P28 `10cf7d8`. The entry covers the interactive slash menu in a trusted Workspace. C03 supplies the collision, origin and selection behavior. C10 supplies the open-menu update, new-directory discovery, reload wording and Provider exchange. The command tags and base-directory line use the short functional text under ADR 0025. Ryuzi sends its own system text and keeps the typed invocation in the transcript. [C03 contributions](../../../fixtures/discovery/contributed-commands-120x40.json), [C10 live reload](../../../fixtures/extensions/skill-command-added-while-running-120x40.json), [C10 prompt exchange](../../../fixtures/extensions/slash-skill-and-command-print.json), [C10 arguments](../../../fixtures/extensions/skill-front-matter-print.json), [ADR 0025](../../../docs/adr/0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md), [ADR 0046](../../../docs/adr/0046-keep-the-comparators-extension-vocabulary-under-ryuzis-names.md).
- S2 on Windows conhost and S5 through a loopback Provider verify the origin row, explicit reload and Tab completion of a colliding user skill, rejection after deletion, the expanded text blocks and their history on reopen, open-menu updates for an existing directory and discovery of a newly created directory after input. Disabling an inline plugin prevents a stale command from reaching the Provider. Disabling a project directory skill prevents its stale selection from running and reveals a same-named user command. The mixed-source skill-versus-command ordering and the `@skills-dir` disable key follow the static rewrite reference. The C03 regression checks the winning user skill's row at 120×40 and 80×24. [P29 terminal tests](../../../tests/terminal_skill_reload.rs), [C03 terminal regression](../../../tests/terminal_discovery.rs).
- The reload total counts contributions available in Ryuzi. The comparator's total includes its bundled skills. Print invocation, model-driven skills, the standalone skills panel, other skill settings and front matter, attached-folder and managed extensions, plugin watching, idle-interval timing and Windows Terminal remain unverified here. Clearance and integration remain pending.

- Review follow-up on 2026-12-13. The watcher and discovery both used recursive enumeration in that follow-up. The [reload checks](../../../tests/terminal_skill_reload.rs) cover a command three directories deep and require transfer approval before a second endpoint receives the expanded prompt on resume. The local invocation and its Provider-facing expansion are separate from local command records.

- Fresh S2 and S5 comparison with Claude Code 2.1.337 on Windows conhost verified the selected origin, expanded Provider blocks, explicit and live reload, refusal after deletion and refusal with slash commands disabled. The live watcher uses the measured depth of two directories, while explicit reload and returning from idle can discover deeper commands. Reload counts include eligible same-name files before menu precedence. Ryuzi rejects stale or disabled selections even when the reference still uses a cached entry. [Comparison, reproduction and remaining differences](../evidence/P29.md).

### 2026-12-13 branch acceptance

The owner accepted the scope recorded in [P29](../clearances/P29.json). This supersedes the earlier pending clearance for those entries. Integration into main remains pending.

The [branch review and verification](../waves/p15-p17-p25-p29-review.md) records both review axes and the final executable checks.

### 2026-12-13 independent review follow-up

User contributions default to the profile directory. A pending selection retains its origin through live refresh, a transfer or Esc. Skill metadata cannot grant permission. The scope includes interactive selection and reload. The standalone skills panel and print invocation remain outside this entry. See [ADR 0055](../../../docs/adr/0055-keep-inspection-read-only-and-grants-explicit.md), the [checks and limitations](../evidence/P29-review.md) and the [branch report](../waves/p15-p17-p25-p29-follow-up.md). Integration remains pending.

### 2026-12-13 recheck of 7e2ccc4

The [recheck](../waves/p15-p17-p25-p29-recheck.md) covers the highlighted row after Tab, stale selections and [large command folders with linked files](../evidence/P29-review.md#large-command-folders-and-links). See the [P29 results](../evidence/P29-review.md). Earlier builds scanned `~/skills` and `~/commands`. The [profile instructions](../../../docs/adr/0055-keep-inspection-read-only-and-grants-explicit.md#user-contributions) explain where to put user files.
