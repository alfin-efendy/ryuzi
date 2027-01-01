---
id: f09-settings-and-policy/29
type: story
title: "The source locks and the managed WebFetch switch act as recorded"
status: ready-for-agent
blocked_by: [26]
covers: [R30, R52]
areas: [managed/source-locks]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 29: The source locks and the managed WebFetch switch act as recorded

## Outcome

The four source locks in managed settings lock permission rules, hooks, tool servers and customization to managed sources, and `permissions.webFetchAllowRulesSkipAsk` lets a WebFetch allow rule win over an ask rule for all other sites. Demo path: in the container image, set each lock and compare which sources apply with the recording.

## Why

Nothing records the source locks, and Ryuzi reads none of them. Spec: f09-settings-and-policy R30, R52. 2.1.345 added `permissions.webFetchAllowRulesSkipAsk` to managed settings: the Model "then fetches the sites that you allow without asking, even if a rule makes it ask about all others". Everywhere else an ask rule beats an allow rule (R15). The recording runs in the disposable Docker container of 26 (product-parity/D35). The lock of the tool servers decides only which sources feed `allowedMcpServers`; the allowlist itself, and the starting or withholding of a server by it, belong to F11 (f11-peer-and-control-protocols R31, spec D3 of this family).

## Interfaces

Consumes (exists at this ticket's base):
- The container image that 26 builds, with the reference's Linux build of version 2.1.358, Ryuzi's Linux build and the mock Provider (from 26).
- Ryuzi reads `managed-settings.json` and `managed-settings.d` from its own system folder as the highest-priority source (from 26).
- The hooks of the settings files and the `.mcp.json` file, which Ryuzi loads today (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Fixtures record the reference's four source locks, taken in the container image: the reference's Linux build of version 2.1.358 with `/etc/claude-code` written inside the container, in print mode against the mock Provider on the container's loopback, with a dummy key, no sign-in and nothing read from the user's home, and with `--network none`. Each lock is set in the managed file, and in the user file to show that it does nothing there. The cases cover, for `allowManagedPermissionRulesOnly`, allow, ask and deny rules in the user, project and local files and in `--settings`, `--allowedTools` and `--disallowedTools` (the reference's text says the command-line deny and ask rules still apply, chunk-w5hzhzjk.js: "allowManagedPermissionRulesOnly"); for `allowManagedHooksOnly`, a hook in each of the user, project and local files and in the managed file; for `allowManagedMcpServersOnly`, `allowedMcpServers` and `deniedMcpServers` in the managed and user files; and for `strictPluginOnlyCustomization`, the values `true`, `false` and an array of surfaces, with a file in each blocked place under the profile and under the project (the reference's text lists `~/.claude/{surface}/`, `.claude/{surface}/`, the hooks of the settings files and `.mcp.json`). For `permissions.webFetchAllowRulesSkipAsk`, the cases are the allow rule `WebFetch(domain:example.com)` with the ask rules `WebFetch`, `WebFetch(domain:*)` and `WebFetch(domain:example.com)`, and a deny rule for the same site, with the key in the managed file, in the user file and absent. Verify: manual: the fixtures exist, and the pull request names the image, the recording steps and the reference build used.
- [ ] AC2 Given `allowManagedPermissionRulesOnly` in a managed file, when a Ryuzi print run starts in the container, then the permission rules of the sources and the command-line rules that the recording shows ignored are ignored, and the ones it shows applied still apply. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given `allowManagedHooksOnly` in a managed file, when a Ryuzi print run starts in the container, then only the hooks the recording shows still run. Verify: a test at the print seam compares the fixture.
- [ ] AC4 Given `allowManagedMcpServersOnly` in a managed file, then the `allowedMcpServers` that Ryuzi's settings reader hands on holds the managed source's entries only, and `deniedMcpServers` still merges from every source, as the recording says. Verify: a unit test of the settings reader compares the fixture. The run that starts or withholds a server is F11's.
- [ ] AC5 Given `strictPluginOnlyCustomization` in a managed file with each value of AC1, then a surface the recording shows blocked is read from no profile folder (`~/.ryuzi/{surface}/`), no project folder (`.ryuzi/{surface}/`), no settings hooks and no `.mcp.json` (ADR 0004 and ADR 0005 give the names), and the managed sources still apply. Verify: a test at the print seam compares the fixture.
- [ ] AC6 Given each case of `permissions.webFetchAllowRulesSkipAsk`, then the fetch runs, asks or is denied as recorded, a deny rule always wins, and the key in the user file changes nothing. Verify: a test at the print seam compares the fixture.
- [ ] AC7 No step of this ticket writes a folder or a registry key of the development machine. Verify: manual: the pull request shows each run inside the container, and a search of the new tests and scripts finds no Windows system folder path and no policy key.
- [ ] AC8 The ledger rows of R30 and R52 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec, run inside the container image: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk. A unit test of the settings reader for AC4.

## Scope

Owns: managed/source-locks.
Touches shared: none.
Out of scope: The files themselves (26). The locks inside `sandbox`, such as `sandbox.network.allowManagedDomainsOnly`, which act on a real sandbox alone (f08-actions-and-tools/25). The allowlist and denylist keys of one feature, such as `allowedMcpServers` and `allowedHttpHookUrls` (F11 and F10, spec D3). The parts of the reference's text about plugins and their marketplaces, and about the Claude desktop app (F10 and product-parity/D17).

## Open questions

None.
