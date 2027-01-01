---
id: f11-peer-and-control-protocols/27
type: story
title: "mcp remove takes -s"
status: ready-for-agent
blocked_by: [21]
covers: [R28]
areas: [cli/mcp-remove]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 27: mcp remove takes -s

## Outcome

`mcp remove <name> -s <scope>` removes a server from the named scope, and without `-s` from the one scope that holds it. Removing a server also clears its saved sign-in. Demo path: add the same name to two scopes and remove one with `-s`.

## Why

`-s` and `--scope` are refused (`apps/cli/tests/cli_mcp.rs::unsupported_forms_leave_the_peer_for_plain_removal`). In the reference, `mcp remove` also clears the server's sign-in tokens, its client secret and its entry in the needs-auth cache (`chunk-ra28q5dq.js`, the remove handler), so the saved state of ADR 0050 must go with the server. Spec: f11-peer-and-control-protocols R28.

## Interfaces

Consumes (exists at this ticket's base):
- `per-server sign-in state in the protected store of ADR 0050` (from 21): the state this command clears.
- The code and tests of the executable as they stand, with `mcp remove` and its fixture replays in `apps/cli/tests/cli_mcp.rs` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `mcp remove` is recorded as fixtures beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. Each step is one print-mode run of the harness, as `tests/fixtures/protocols/mcp-cli-add-list-get-remove.json` records them. The cases are: (a) `-s` and `--scope` for each of `local`, `user` and `project`, before and after the name, on a name that exists in one scope and on a name that exists in two; (b) `-s` with a scope that does not hold the name while another scope does, and with a scope that holds no server at all; (c) `-s` with a value that is not a scope; (d) a name that exists in two or three scopes, with no `-s`; (e) a missing name close to a configured one, and more than eight configured names; (f) a server of an HTTP peer that needs a sign-in, removed after a sign-in state was saved. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `-s` with a scope that holds the name, then only that entry is removed, and stdout, stderr, exit status and the files equal case (a). By static reading, the confirmation line shows the name without quotes when `-s` is given and with quotes when it is not (`chunk-ra28q5dq.js`), and the recording confirms or corrects that. Verify: a test at AS1 compares the fixtures.
- [ ] AC3 Given `-s` with a scope that does not hold the name, a value that is not a scope, and the cases (d) and (e), then stdout, stderr and exit status equal the recording, and no file changes. The recorded hints name `claude mcp remove <name> -s <scope>`, which becomes `ryuzi mcp remove <name> -s <scope>` (ADR 0003). Verify: a test at AS1 compares the fixtures.
- [ ] AC4 Given a server with saved sign-in state in the protected store, when `mcp remove` removes it, then that state and the saved client secret are gone from the store, and the state of another server is untouched. Verify: a unit test of the store, and a test at AS5 that signs in to two peers, removes one and checks both stores.
- [ ] AC5 The entries `["mcp", "remove", "--scope", "user", "p"]` and `["mcp", "remove", "p", "-s", "user"]` are removed from `unsupported_forms_leave_the_peer_for_plain_removal` in `apps/cli/tests/cli_mcp.rs`, and the other entries of that test still pass. Verify: `cargo test --test cli_mcp` passes.
- [ ] AC6 The existing cases `apps/cli/tests/cli_mcp.rs::remove_ambiguous_name_keeps_all_scopes` and `apps/cli/tests/cli_mcp.rs::remove_missing_lists_existing_names` pass, unless the recording of AC1 shows other text for the case they pin. Then they are replaced by the recording's text, because no fixture records their present text. Verify: `cargo test --test cli_mcp` passes.
- [ ] AC7 The ledger row of R28 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, stderr, the exit status and the settings files. AS5 of the root spec for AC4: the controlled peer `tools/mcp-peer`. A unit test of the store.

## Scope

Owns: cli/mcp-remove.
Touches shared: the `mcp` parser (`Command` and `parse` in `apps/cli/src/adapters/input/cli/mcp.rs`) and `apps/cli/tests/cli_mcp.rs` (its own entries of the refusal test only).
Out of scope: `mcp add` (the ticket of R25), the refusal to remove a server that managed policy provides (ticket 29), and a name that starts with `claude.ai ` (a hosted connector, R34, deferred).

## Open questions

None.
