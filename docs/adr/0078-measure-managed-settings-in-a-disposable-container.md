# 0078. Measure managed settings in a disposable container

- Status: accepted
- Date: 2026-12-18
- Decided by: under owner delegation
- Kind: process (agent's call). A measurement decision that changes no product behavior, so it is neither parity nor a deliberate difference.
- Deviates from reference: no
- Spec: f09/R27; f09/R28; f09/R29; f09/R30; f10/R68
- Amends: 0016 (its measurement clause only)
- Amended by: 0103
- Superseded by: none

## Context

[ADR 0016](0016-no-remote-managed-settings-or-policy-requests.md) let F09's managed-settings entries rest on static reading until a disposable machine exists that may receive machine-wide files and policy keys. A later plan measured the file tier on the development machine, with `CLAUDE_CODE_MANAGED_SETTINGS_PATH` pointed at a temporary folder.

Static reading of the pinned build 2.1.337 shows that this variable moves nothing. The override hook that would read it is compiled empty, so the build always reads the system folder of its platform: `C:\Program Files\ClaudeCode` on Windows and `/etc/claude-code` on Linux. The build reads the HKLM and HKCU keys through its MDM reader, which never calls that hook.

On 2026-12-18 the owner asked why the measurement could not run on this machine directly, in WSL or in Docker. The orchestrating agent decided under the owner's delegation.

## Decision

- Managed settings are measured in a disposable Docker container on the development machine. The container runs the comparator's Linux build of version 2.1.337 against the mock Provider in `tools/mock-provider`, with a dummy key and no account.
- The measurement writes `/etc/claude-code` inside the container only. It writes no folder and no registry key of the development machine.
- The container measures the file tier (`managed-settings.json` and the `managed-settings.d` folder), `managedSourcesBehavior` and `parentSettingsBehavior`, and the parent tier from `--managed-settings` and `--managed-settings-in-initialize`. It also measures the admin env union (`CLAUDE_CODE_DISABLE_ADMIN_ENV_UNION`) and the policy helpers.
- The composition logic is the same code on every platform, so the Linux build stands for the Windows build there.
- The Windows folder path and the HKLM and HKCU keys stay on static reading until a disposable Windows machine exists.

This replaces the third bullet of ADR 0016's Decision. The rest of ADR 0016 stands: Ryuzi never requests remote managed settings or policy limits, and file-based managed settings stay in F09 at Ryuzi's own locations.

**Amended 2027-01-01 (see 0103).** The container runs the Linux build of the version that ADR 0103 names, 2.1.358. The static reading above stays that of 2.1.337.

## Options not chosen

- This machine directly: writing `C:\Program Files\ClaudeCode` or the policy keys would also change the policy of the comparator installed on it.
- A path variable on this machine: the pinned build ignores `CLAUDE_CODE_MANAGED_SETTINGS_PATH`, so it cannot isolate a run.
- WSL: its Linux build would also read `/etc/claude-code`, but in a distribution that outlives the run, so the write would not be disposable.
- Waiting for a disposable Windows machine for every managed source: it leaves on static reading what the container can measure now.

## Consequences

- F09 tickets 26 to 29 and F10 ticket 41 record the comparator in the container. Ryuzi's comparison tests run in the same container, where Ryuzi reads its own system folder.
- Ryuzi's Linux build is only the harness of these comparisons, not a Linux parity result ([product-parity](../specs/2026-12-17-product-parity/spec.md) D16).
- The ledger row of f09/R27 keeps a gap for the Windows folder path and the HKLM and HKCU keys until a disposable Windows machine exists.
- D35 of the root spec records this decision.

## Evidence

- Static reading of the pinned build, recorded in the [F09 register](../specs/2026-12-18-f09-settings-and-policy/research/register.md): the folder resolver returns the platform folder unless the hook `YSr` returns a value, and `YSr` is compiled as `function YSr(){return}` (chunk-w5hzhzjk.js). No module reads the variable's value (chunk-gw03y702.js registers it, and nothing imports the getter). The HKLM and HKCU tiers come from the MDM reader (chunk-2bzq81y4.js).
- The owner's question of 2026-12-18, why not this machine directly, WSL or Docker, answered by this decision.
