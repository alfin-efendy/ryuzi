---
id: f10-extensions-and-hooks/65
type: story
title: "A plugin is installed from a git repository of its own"
status: ready-for-agent
blocked_by: []
covers: [R58]
areas: [plugins/git-entry]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 65: A plugin is installed from a git repository of its own

## Outcome

`plugin install` takes a plugin whose marketplace entry names a GitHub repository, another git address or a folder inside a repository, at the branch, tag or commit it names. Demo path: list a plugin with the source `git-subdir` in a directory marketplace and install it.

## Why

Ryuzi refuses every entry that is not a folder of the marketplace or a command, and most public marketplaces list their plugins by repository. Ticket 33 is done and its ledger row keeps this gap. Spec: f10-extensions-and-hooks R58.

Static reading of the reference, which the recording confirms or corrects (chunk-w5hzhzjk.js, `Wt`):

- `github` has `repo`, `url` has a git address, and `git-subdir` has `url` and `path`. Each may have `ref`, a branch or tag, and `sha`, a full commit id.
- For `git-subdir` only the named folder is checked out, "as a partial clone (--filter=tree:0)".

## Interfaces

Consumes (exists at this ticket's base):
- The clone of a marketplace with its settings, its time limit, its order of SSH and HTTPS for GitHub and its messages (existing, `crates/ryuzi-engine/src/adapters/output/plugins/fetch.rs`).
- `plugin install`, its version choice, its cache and its records (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with git as product-parity D38 sets it, when a marketplace on disk lists plugins with the sources `url` and `git-subdir` at `file` addresses and `github` led to a local folder by `insteadOf`, then the cache, the records, stdout, stderr and the exit status of `plugin install`, `plugin update` and a session that loads the plugin are recorded for: no `ref`; a branch; a tag; a `sha` that the branch holds and one it does not; a `path` that is missing and one that leads out; a repository without a manifest; one with a submodule; a remote that does not answer within the time limit; and `--json`. Verify: the new fixture tests/fixtures/extensions/plugin-git-entries-print.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each of the three sources, then the plugin's folder is copied into the cache, and the record has the version and commit of the fixture. Verify: a test at AS1 for each source compares the files.
- [ ] AC3 Given `ref` and `sha`, then that state is installed, and a `sha` that cannot be found is refused with the recorded words. Verify: a test at AS1 for each case.
- [ ] AC4 Given `git-subdir`, then only the named folder is fetched, and a path that leaves the repository is refused before anything is fetched. Verify: a test at AS1 reads the arguments of git and the folder after the install.
- [ ] AC5 Given a plugin installed this way, then `plugin update` and the automatic pass move it to the newer commit or keep it at its `sha`, as recorded. Verify: a test at AS1 for both.
- [ ] AC6 Given each failure of the fixture, then the message and the exit status equal it, nothing is left in the cache, and no address shows a user or a password. Verify: a test at AS1 for each case.
- [ ] AC7 The ledger row of R58 cites the new fixture and tests and loses the git sources from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: runs with repositories on disk and a logging stand-in for ssh, observed through the profile's files and stdout.

## Edge cases to pin

- A branch whose name begins with `-` is a name and not an option of git.
- A file that Git LFS holds comes as a pointer, as 69 builds it for a marketplace.
- On macOS, Apple's git with the login in the keychain (2.1.348) belongs to the further platforms phase, and 44 keeps it.

## Scope

Owns: plugins/git-entry.
Touches shared: the clone code of marketplaces.
Out of scope: npm packages and archives (66), the packages a plugin itself needs (67), and the forms of a marketplace's own source (32, done).

## Open questions

None.
