---
id: f10-extensions-and-hooks/32
type: story
title: "Marketplaces come from other sources and list, remove and update"
status: ready-for-agent
blocked_by: [34]
covers: [R56, R57]
areas: [plugins/marketplace-sources]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 32: Marketplaces come from other sources and list, remove and update

## Outcome

Marketplaces from GitHub, git, a URL, npm, a file or a zip are fetched with the git options and variables the reference reads, and `plugin marketplace list`, `remove` and `update` list, remove and refresh them. Demo path: add a marketplace from a local git folder and run `plugin marketplace list`.

## Why

Nothing records a marketplace from another source, and Ryuzi answers the three forms as unsupported. Spec: f10-extensions-and-hooks R56, R57.

## Interfaces

Consumes (exists at this ticket's base):
- `plugin marketplace add <directory>` and the records it writes in `known_marketplaces.json` and `extraKnownMarketplaces` (existing).
- `plugin uninstall <plugin>` removes an installed plugin's cache copy, install record, enabled flag and saved options as the reference does (from 34). Removing a marketplace uninstalls the plugins of the marketplace the same way.
Produces (exact, because 33 builds on it):
- `plugin marketplace add <source>` accepts each source kind of R56 and records the marketplace as the reference does

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each marketplace source kind and for `plugin marketplace list`, `remove` and `update` is recorded as a fixture beside the existing ones. The recording follows the probe harness: print mode, a fresh profile and workspace, every address on loopback, no file of the user's home read, and git with `GIT_ALLOW_PROTOCOL=file`, `GIT_TERMINAL_PROMPT=0` and a logging `GIT_SSH_COMMAND` stub (product-parity D38). A git source is a local folder or a `file` address. A URL source and an npm source (with the `registry` member set to a loopback registry) are served from loopback. A GitHub `owner/repo` source is recorded as far as loopback allows: its HTTPS attempt through a loopback proxy and its fallback through the logging stub. Verify: manual: the fixture exists, and the pull request names the recording steps, the reference build used and each source kind or step that loopback could not reproduce.
- [ ] AC2 Given a marketplace from each source kind that the recording could fetch, when `plugin marketplace add <source>` runs, then the checkout, `known_marketplaces.json` and the settings equal the recording, and so do stdout, stderr and the exit status after ADR 0003's identity substitution. Verify: a test at AS1 per source kind against loopback servers or local folders.
- [ ] AC3 Given `--sparse` with paths, a git remote that does not answer within `RYUZI_PLUGIN_GIT_TIMEOUT_MS`, `RYUZI_PLUGIN_PREFER_HTTPS` and `RYUZI_PLUGIN_KEEP_MARKETPLACE_ON_FAILURE`, then the checkout, the attempts the stub logs and the kept or removed marketplace equal the recording. The three variables are the reference's `CLAUDE_CODE_PLUGIN_GIT_TIMEOUT_MS`, `CLAUDE_CODE_PLUGIN_PREFER_HTTPS` and `CLAUDE_CODE_PLUGIN_KEEP_MARKETPLACE_ON_FAILURE` under ADR 0004. Verify: a test at AS1 per variable and for `--sparse`.
- [ ] AC4 Given `plugin marketplace list`, `remove` and `update`, each with `--json`, and `remove` with `--scope`, then stdout, stderr and the exit status equal the recording. A removal also uninstalls the marketplace's plugins and prints them. Verify: a test at AS1 per form.
- [ ] AC5 Given `FORCE_AUTOUPDATE_PLUGINS` (a name without the `CLAUDE_` prefix, so ADR 0004 leaves it unchanged), `DISABLE_AUTOUPDATER` set and an installed plugin whose marketplace holds a newer version, then the cache and the records after a print run with the variable and after the same run without it equal the recording of those two runs. Verify: a test at AS1 compares both runs.
- [ ] AC6 The ledger rows of R56 and R57 in `ledger.md` have the state `delivered` with the new tests as proof and no gap, and `index.md` is regenerated with `make docs-index`. A source kind that the recording could not reproduce keeps the row `partial` and names that source in the gap (product-parity D37). Verify: read the rows, then `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, with loopback servers and local git folders.

## Scope

Owns: plugins/marketplace-sources.
Touches shared: none.
Out of scope: Adding a directory marketplace (31). `plugin install --marketplace` (33). The vendor's official marketplace (R69, withdrawn) and `--claudeai` (R70, deferred). The recording uses only loopback addresses and local folders.

## Hints (may be stale)

- The marketplace source forms the reference accepts are in `chunk-w5hzhzjk.js` (for example the `source` members `git`, `npm`, `file` and `directory`), and the `plugin marketplace` commands are in `chunk-vvyf5z0n.js` and `chunk-y1d3dy3t.js`.

## Open questions

None.
