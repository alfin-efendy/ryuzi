---
id: f09-settings-and-policy/06
type: story
title: "--restricted removes the code-running tools and the file sources"
status: ready-for-agent
blocked_by: [03]
covers: [R8]
areas: [settings/restricted]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: --restricted removes the code-running tools and the file sources

## Outcome

`--restricted` and `RYUZI_RESTRICTED` remove the code-running tools and ignore the user, project and local files, while `--settings` still applies. Demo path: run `ryuzi -p --restricted` and compare the tools offered and the settings applied with the recording.

## Why

Nothing records restricted mode. Ryuzi shows `--restricted` in help only and reads no restricted-mode variable. By ADR 0004, the reference's `CLAUDE_CODE_RESTRICTED` is `RYUZI_RESTRICTED`. Spec: f09-settings-and-policy R8.

By the option's help text (chunk-ht86dyvc.js: "removes the built-in tools that run commands or code (Bash, PowerShell and the other code-running tools) and WebFetch unless --tools names them"), the tools removed include WebFetch. The recording shows the whole set. The reference reads the variable (chunk-71qygjwr.js: "iVe(){return Ie(process.env.CLAUDE_CODE_RESTRICTED)}"). The recording decides which values of the variable count.

## Interfaces

Consumes (exists at this ticket's base):
- The `--settings` source: a settings source ranked after the local file and before managed settings, loaded from the file or the inline JSON that `--settings` names, in print mode and in the shell (from 03).
Produces (exact, because 38 builds on it):
- `restricted mode, as the option and RYUZI_RESTRICTED turn it on`

## Acceptance criteria

- [ ] AC1 Fixtures record the reference's restricted mode, through the stock harness (print mode and a terminal, against the scripted mock Provider on loopback, with a dummy key, no sign-in and nothing read under the user's home): the option, the variable with the values `1`, `true`, `0` and an empty value, the tools the request offers, user, project and local files that each set `model` and a permission rule, `--settings` that sets `model`, and `--tools` that names a code-running tool. Each print run records the names of the tools in the request, the model of the request and the decision on a call. Verify: manual: the fixtures exist in `tests/fixtures/settings/`, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `--restricted`, when a print run starts, then the request offers none of the tools that the recording shows removed (it includes the code-running tools and WebFetch), and the user, project and local files apply to nothing, neither `model` nor a permission rule nor `env`. Verify: a test at the print seam compares the fixtures.
- [ ] AC3 Given `--restricted` and `--settings` that sets `model`, then the `--settings` model applies. Verify: a test at the print seam compares the fixture.
- [ ] AC4 Given `RYUZI_RESTRICTED` with a value that the recording shows to count, then the run behaves as with the option, and a value that does not count leaves it off. Verify: a test at the print seam compares the fixtures.
- [ ] AC5 Given `--restricted`, when the shell starts, then the tools and the files apply as the recording of AC1 shows. Verify: a test at the shell seam compares the fixture.
- [ ] AC6 The ledger row of R8 in `ledger.md` has the state `partial` with the new tests as proof. Its gap names the effects that 38 builds, and the clause "unless `--tools` names them": Ryuzi has no `--tools` option before f08-actions-and-tools/10, and the recording of AC1 is the fixture that clause is compared against. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk. AS2 for the shell: a pseudo-console at 120x40 on conhost.

## Scope

Owns: settings/restricted.
Touches shared: none.
Out of scope: Managed settings with restricted mode (26 records and compares that case). The `--tools` option, which f08-actions-and-tools/10 builds. The other effects that the option's help text names (38): no plugin language servers, file tools confined to the working directories, `bypassPermissions` refused, and writes to settings, git and tool-configuration files approved only by a person or the permission handler.

## Open questions

None.
