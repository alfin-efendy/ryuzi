---
id: f10-extensions-and-hooks/64
type: story
title: "Managed pluginRedirects moves a plugin to its vetted copy"
status: draft
blocked_by: [41, 63]
covers: [R79]
areas: [plugins/redirects]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 64: Managed pluginRedirects moves a plugin to its vetted copy

## Outcome

An organization's managed settings name a copy of a plugin in a marketplace of its own, and the people who use the plugin go on with that copy, with the same switch, options and data. Demo path: redirect an installed plugin in the container's managed file and run `plugin list`.

## Why

The changelog says for 2.1.352: "Added `pluginRedirects` managed setting: organizations can move users from a plugin to a vetted copy in a marketplace they manage, keeping its enabled state and non-secret options". 2.1.353 fixed the loss of settings, secrets and data when the old marketplace had stopped listing the plugin and `forceRemoveDeletedPlugins` was on. Ryuzi does not know the key. Spec: f10-extensions-and-hooks R79.

The strings of 2.1.358 hold the warnings for an entry that is ignored: it is listed in managed `prependPlugins` or `appendPlugins`; it is given twice in different letter case, where the later one wins; or its target is itself redirected, where the entry has to name the final id.

## Interfaces

Consumes (exists at this ticket's base):
- `the move of an installed plugin to another id, with its enabled state, options and data` (from 63)
- The managed plugin keys, and the container's recording of them (from 41).
- Ryuzi's reader of managed settings and the container image (from `f09-settings-and-policy/26`, a ticket of another spec).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `pluginRedirects` is recorded in the container image of `f09-settings-and-policy/26` with its Linux build 2.1.358, as tests/fixtures/extensions/plugin-redirects-print.json: a redirect of a plugin that is installed at each scope, with options, with a secret and with data; one whose old marketplace no longer lists it, with `forceRemoveDeletedPlugins` true; each of the three ignored entries; a target that cannot be fetched; and the key in the user's, the project's and the local file. Nothing is written to a folder or a registry key of the development machine. Verify: manual: the fixture exists, and the pull request names the image, the recording steps and the reference build.
- [ ] AC2 Given a redirect, then the plugin is installed from the new marketplace and loaded in the old one's place, with its enabled state, its plain options and its data, and without its secrets, as recorded. Verify: a test at AS1 inside the container image compares the files.
- [ ] AC3 Given a plugin whose old marketplace dropped it, then the redirect moves it before anything of it is deleted. Verify: a test at AS1 inside the container image.
- [ ] AC4 Given each ignored entry, then the recorded warning is shown and the plugin stays as it is. Verify: a test at AS1 inside the container image for each.
- [ ] AC5 Given the key in a file that is not managed, then it changes nothing. Verify: a test at AS1.
- [ ] AC6 The ledger row of R79 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec, run inside the container image, with a managed settings file in Ryuzi's own system folder `/etc/ryuzi` there.

## Edge cases to pin

- A target that cannot be fetched leaves the old plugin in use, and the data that could not be moved is told as recorded.

## Scope

Owns: plugins/redirects.
Touches shared: none.
Out of scope: the other managed plugin keys (41), and managed settings in general (F09).

## Open questions

- Waits for `f09-settings-and-policy/26`, which builds the container image and Ryuzi's managed settings reader. Nothing else is open: this ticket becomes `ready-for-agent` once 26 is done.
