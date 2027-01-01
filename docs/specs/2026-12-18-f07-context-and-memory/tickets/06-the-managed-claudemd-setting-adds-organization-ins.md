---
id: f07-context-and-memory/06
type: story
title: "The managed claudeMd setting adds organization instructions"
status: draft
blocked_by: []
covers: [R9]
areas: [context/managed-instructions]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: The managed claudeMd setting adds organization instructions

## Outcome

The `claudeMd` value of the managed settings adds organization-managed instructions to the request, and the same key in any other source is ignored. Demo path: in the container image, place a managed settings file with `claudeMd` and read the request.

## Why

Nothing records the value, and Ryuzi reads no managed settings file (`--managed-settings` accepts only the bypass-permissions switch today). Spec: f07-context-and-memory R9. The reference reads its managed file from the system folder of its platform and ignores `CLAUDE_CODE_MANAGED_SETTINGS_PATH`, so the recording runs in a disposable container (ADR 0078, product-parity/D35).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing): the walk that loads the instruction files and the settings files.
- The container image of `f09-settings-and-policy/26`, built from a Dockerfile in the folder tools/managed-settings-container, which holds the reference's Linux build 2.1.358, Ryuzi's Linux build and the mock Provider. It is a ticket of another spec, so no edge of this set holds it (see Open questions).
- Ryuzi's managed settings source, `managed-settings.json` in `/etc/ryuzi` (Ryuzi's identity substitution of `/etc/claude-code`, ADR 0004), which `f09-settings-and-policy/26` builds as the highest-priority source.
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run in the container image, with `/etc/claude-code/managed-settings.json` written inside the container only, when `claudeMd` is set in that managed file and also in a user settings file, in print mode, then the observations are recorded in a new fixture: where the managed text sits in the request, its label, that the text of the user file is absent, and that a `claudeMdExcludes` pattern which matches everything leaves the managed text in place. Verify: the new fixture tests/fixtures/context/managed-claude-md-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same cases in the container with `managed-settings.json` in `/etc/ryuzi`, then the managed text is in the request in the recorded place with the recorded label, and the text from the user file is not. The text of the setting is compared verbatim, and the words around it by the facts they carry (ADR 0025). Verify: a test at the executable seam compares the fixture.
- [ ] AC3 The ledger row of R9 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec, run inside the container image: print runs with pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The existing tests of the area stay as guards.

## Scope

Owns: context/managed-instructions.
Touches shared: none.
Out of scope: managed policy, its sources, the Windows folder and the policy keys, and their trust rules (F09, ADR 0078). The `claudeMdExcludes` setting itself, which ticket 05 builds. Its description says that managed files cannot be excluded, and AC1 and AC2 hold that.

## Hints (may be stale)

Read the one key through the loader that `f09-settings-and-policy/26` gives, and name in the pull request how the file was found. Write the fixture in the form of `tests/fixtures/context/instruction-files-print.json`.

## Open questions

- This ticket needs the container image and the managed settings source of `f09-settings-and-policy/26`, a ticket of another spec, at its base. The ticket set cannot hold an edge to another spec, so the order is the orchestrator's: the ticket starts after `f09-settings-and-policy/26` is done. The ticket stays `draft` until the orchestrator confirms the order.
