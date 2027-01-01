---
id: f10-extensions-and-hooks/41
type: story
title: "Managed settings restrict plugins and marketplaces"
status: draft
blocked_by: [26]
covers: [R68]
areas: [plugins/managed-restrictions]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 41: Managed settings restrict plugins and marketplaces

## Outcome

`strictKnownMarketplaces` (alias `allowedMarketplaces`), `blockedMarketplaces`, `disableCommandPluginSources`, `disableSideloadFlags`, `appendPlugins`, `prependPlugins` and `pluginTrustMessage` restrict plugins as the reference does. Demo path: block a marketplace in managed settings and run `plugin marketplace add` on it.

## Why

Nothing records the managed plugin keys yet, and Ryuzi reads none of them. Spec: f10-extensions-and-hooks R68. They are measured in the disposable Docker container image that f09-settings-and-policy/26 builds (product-parity/D35, ADR 0078).

## Interfaces

Consumes (exists at this ticket's base):
- The container image built from the Dockerfile in tools/managed-settings-container: the reference's Linux build of version 2.1.358, Ryuzi's Linux build and the mock Provider (from f09-settings-and-policy/26, a ticket of another spec).
- Ryuzi's reader of `managed-settings.json` and `managed-settings.d` in its own system folder `/etc/ryuzi`, as the highest-priority source (from f09-settings-and-policy/26).
- `--plugin-dir` and `--plugin-url`, which Ryuzi parses (`--plugin-dir` existing, `--plugin-url` from 26), and `--agents` (existing).
- `plugin marketplace add` and `plugin install` from a directory marketplace (existing).

Produces (exact):
- Ryuzi's reading of the managed plugin keys, to which 64 adds one.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the seven managed plugin keys is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. It is taken in the container image: the reference's Linux build of version 2.1.358 with `/etc/claude-code` written inside the container, against the mock Provider with a dummy key and no account. Nothing is written to a folder or a registry key of the development machine. The recording covers `hostPattern` and `pathPattern` entries of the allowlist, `disableCommandPluginSources` unset beside `allowManagedHooksOnly` true, a plugin that managed `enabledPlugins` turns on and that cannot be installed, each key set in the managed file, and each key set in the user, project and local files, which the reference ignores for the keys it honors from managed settings only, and for `strictKnownMarketplaces` with `allowedMarketplaces` in one file. Verify: manual: the fixture exists, and the pull request names the image, the recording steps and the reference build used.
- [ ] AC2 Given `strictKnownMarketplaces` (or `allowedMarketplaces`) in managed settings, then only the listed sources can be added as marketplaces, entries match exactly except a github entry `{"source":"github","repo":"owner/*"}` that allows every repository of the owner. An entry `hostPattern` is a pattern for the host of a network source and `pathPattern` one for the path of a file or folder source (chunk-w5hzhzjk.js). A blocked source is refused before anything is downloaded or written. Given `blockedMarketplaces`, then the listed sources are refused the same way, and an entry that names a branch or tag in `ref` also refuses every full commit id of that repository. Given both alias keys in one file, then the alias is ignored with the recorded warning. Verify: a test per key at AS1 compares the fixture.
- [ ] AC3 Given `disableSideloadFlags` true in managed settings, then `--plugin-dir`, `--plugin-url`, `--agents` and `--mcp-config` (not the one an SDK host passes) are rejected at start-up as recorded, and the same key in a user, project or local file changes nothing. Verify: a test per flag at AS1 compares the fixture.
- [ ] AC4 Given `prependPlugins` and `appendPlugins` listing `plugin@marketplace` ids that managed `enabledPlugins` sets true, then those plugins' hooks run first, or last among plugins, in the listed order as recorded, and in the project, local and `--settings` sources the two keys change nothing. The comparator's built-in plugins are not copied (ADR 0046, Consequences), so the recorded order is compared among the plugins that are not built in. Verify: a test per key at AS1 compares the fixture.
- [ ] AC5 Given `pluginTrustMessage` in managed settings, then the plugin trust warning shown before an installation ends with that message as recorded, and the same key in another source changes nothing. Given `disableCommandPluginSources` true, then it is read from managed settings only, and no plugin whose source is a command is installed, updated or asked about again. Given it is unset, then it follows `allowManagedHooksOnly`, and false allows such plugins. Verify: a test per key at AS1 compares the fixture.
- [ ] AC6 Given a plugin that managed settings turn on and that cannot be installed, then the recorded warning names it, in the shell and in a print run, and the run goes on (2.1.340: "Added warnings when a plugin that your organization set up can't be installed"). Verify: a test at AS1 inside the container image compares the fixture.
- [ ] AC7 The ledger row of R68 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: read the row, run `make docs-index`, and `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec, run inside the container image, with a managed settings file in Ryuzi's own system folder `/etc/ryuzi` there.

## Scope

Owns: plugins/managed-restrictions.
Touches shared: none.
Out of scope: Reading managed settings in general (F09), and `strictPluginOnlyCustomization` and `allowManagedHooksOnly` (F09). The `{"source":"skills-dir"}` entry of the two marketplace lists, which no row of the spec owns, and managed `pluginRedirects` (64).

## Open questions

- Waits for f09-settings-and-policy/26, which builds the container image and Ryuzi's managed settings reader. This ticket becomes ready-for-agent once 26 is done, with the image and the reader confirmed under Consumes.
