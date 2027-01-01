---
id: f10-extensions-and-hooks/66
type: story
title: "A plugin is installed from npm or from an archive"
status: ready-for-agent
blocked_by: []
covers: [R58]
areas: [plugins/package-entry]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 66: A plugin is installed from npm or from an archive

## Outcome

`plugin install` takes a plugin whose marketplace entry names an npm package or a zip file on the web, and checks what it downloaded. Demo path: serve a package from a loopback registry, list it with the source `npm` and install it.

## Why

Ryuzi refuses both sources. Ticket 33 is done and its ledger row keeps this gap. Spec: f10-extensions-and-hooks R58.

Static reading of the reference, which the recording confirms or corrects (chunk-w5hzhzjk.js, `Wt`; chunk-19h2agpx.js):

- `npm` has `package`, a `version` or range, and a `registry`. The package is fetched with `npm pack` without running its scripts, and the download has to match the checksum that the registry reports. A package that links a repository or a folder is refused.
- `archive` has an https `url` that may not lead to this computer, a `sha256`, and `headers` or `headersHelper`. The plugin may lie one folder deep in the zip. Without a version, the checksum is the version.

The changelog says for 2.1.354: "Changed plugins installed from npm to need npm 7 or later; a wrapper around `npm` has to pass on `NODE_OPTIONS` and stay in the same folder". The strings hold the message: `Plugins from npm need npm 7 or later on Node.js, and NODE_OPTIONS must reach it.`

## Interfaces

Consumes (exists at this ticket's base):
- `plugin install`, its version choice, its cache and its records (existing).
- The download of a marketplace file with its redirects and its rule about private addresses, and the reader of zip files (existing).
- The runner that starts a program so that it asks nobody (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a marketplace on disk lists plugins with the source `npm` and a registry on loopback, then the cache, the records, stdout, stderr and the exit status are recorded for: no version, an exact one and a range; a version that does not exist; a download that does not match its checksum; a package with an install script; one with a link and one with a path that leads out; a package name that is a repository address; npm 6; no npm at all; an npm that does not answer for two minutes; and `plugin update` to a newer version. The case of `archive` at a loopback address is recorded as its refusal, because the reference fetches archives over https from other hosts only. Verify: the new fixture tests/fixtures/extensions/plugin-npm-and-archive-entries-print.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given an npm entry, then the package's files are in the cache under the recorded version, and no script of the package ran. Verify: a test at AS1 with the loopback registry compares the files and finds no trace of the script.
- [ ] AC3 Given each refused package, then the message and the exit status equal the fixture and nothing is left in the cache. Verify: a test at AS1 for each case.
- [ ] AC4 Given npm older than 7, or none, then the install is refused with the recorded words, naming Ryuzi where they name the product. Given an npm that does not answer, then the install ends at the recorded time with the reason, where 2.1.337 hung for up to 10 minutes (2.1.341), and no program is left. Verify: a test at AS1 with a stand-in for npm for each case, the last with a shorter limit.
- [ ] AC5 Given an archive entry, then the zip is fetched over https, checked against `sha256`, unpacked with one wrapping folder removed and installed, with `headers` sent to that address only. Given a wrong checksum, a plain `http` address, one of this computer or its network, or an entry that leads out of the folder, then it is refused. Verify: unit tests of the fetch with a stand-in server, because no recording can hold an https host.
- [ ] AC6 Given `headersHelper`, then its command runs from the profile folder and its JSON headers are sent, and its output is in no message and no log. Verify: a test with a helper that prints a marker, which no output holds.
- [ ] AC7 The ledger row of R58 cites the new fixture and tests, loses the two sources from its gap and says that the archive's download is read from the reference and not recorded. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec with a loopback registry and a stand-in for npm, observed through the profile's files and stdout.

## Edge cases to pin

- A zip or a package larger than the recorded limit, or with more entries than it, is refused while it is read.
- Two entries of a package that are the same file on Windows are refused.
- Lifecycle scripts never run, whatever `npm` settings the user has.

## Scope

Owns: plugins/package-entry.
Touches shared: the zip reader and the download code.
Out of scope: git sources (65), and the packages that a plugin itself needs (67).

## Open questions

None.
