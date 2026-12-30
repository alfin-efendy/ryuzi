---
id: f11-peer-and-control-protocols/29
type: story
title: "Managed policy decides which tool servers may run"
status: draft              # waits for the order against f09-settings-and-policy/26, see Open questions
blocked_by: [26]
covers: [R31]
areas: [mcp/managed-policy]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 29: Managed policy decides which tool servers may run

## Outcome

`allowedMcpServers`, `deniedMcpServers`, `managedMcpServers`, `managed-mcp.json`, `disableLocalMcpServers`, `disableDirectMcpSkills` and `RYUZI_MCP_ALLOWLIST_ENV` decide which servers run, which may be added and what `mcp list`, `mcp get` and `mcp remove` say about a server. Demo path: deny a server in a settings file and start a print run, then run `mcp add` for it.

## Why

Nothing records the managed server lists or `managed-mcp.json`; Ryuzi accepts the keys as known and applies none. The reference applies the lists to every source of servers, and the same check refuses `mcp add` and `mcp add-json` (`chunk-apeq4vjx.js`, the function that writes an entry). Its managed folder is the system folder of the platform: `C:\Program Files\ClaudeCode` on Windows and `/etc/claude-code` on Linux, which the harness may not write. So the managed cases are recorded in the disposable container of ADR 0078 (product-parity/D35), and the cases with no managed file are recorded in the harness. `CLAUDE_CODE_MCP_ALLOWLIST_ENV` is not a policy list: it makes the environment of a stdio server an allowlist (`chunk-bh762e2f.js`, the stdio branch). By ADR 0004 it is `RYUZI_MCP_ALLOWLIST_ENV`. Spec: f11-peer-and-control-protocols R31.

## Interfaces

Consumes (exists at this ticket's base):
- `mcp list` and `mcp get` (from 26): their status lines, to which this ticket adds the refusal text of a server that policy withholds.
- The container image and Ryuzi's managed settings source of `f09-settings-and-policy/26`: `managed-settings.json` and `managed-settings.d` in `/etc/ryuzi`, as the highest-priority source, and the reference's Linux build 2.1.337 in the image. It is a ticket of another spec, so no edge of this set holds it (see Open questions).
- The settings reader's `allowedMcpServers` and `deniedMcpServers`, which `f09-settings-and-policy/29` narrows to the managed source when `allowManagedMcpServersOnly` is set. It is a ticket of another spec too (see Open questions).
- The code and tests of the executable as they stand, with the settings keys accepted as known (existing).
Produces:
- The check that managed policy runs before an entry is written or a server is started, and the reading of `managed-mcp.json` from `/etc/ryuzi`, which is Ryuzi's identity substitution of `/etc/claude-code` (ADR 0004). Ticket 25 calls the check from `mcp add-json`.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as fixtures beside the existing ones, by the measuring rules of `AGENTS.md`, in two groups. In the harness, with the lists in the user, local and project settings files: (a) `allowedMcpServers` and `deniedMcpServers` with a stdio server and an HTTP server, each allowed, denied, on both lists and unlisted, matched by `serverName`, `serverCommand` and `serverUrl`; (b) an empty `allowedMcpServers`; (c) the same lists given to `--mcp-config` and to `.mcp.json` servers; (d) `mcp add` and `mcp add-json` of a name and an entry that the lists refuse; (e) `CLAUDE_CODE_MCP_ALLOWLIST_ENV` set and unset, with a stdio server that prints its environment names, compared with `tests/fixtures/protocols/mcp-stdio-environment-print.json`; (f) `disableDirectMcpSkills` and `disableLocalMcpServers` in a user settings file, which the reference ignores there. In the container, with `/etc/claude-code` written inside it only, `--network none`, a dummy key and no account: (g) the same lists in `managed-settings.json`; (h) `managedMcpServers` with an `http` entry, a `stdio` entry, and an entry with `${VAR}`; (i) `managed-mcp.json` with and without `${VAR}` in its command, args, url and header values, beside user, project and local servers; (j) `disableLocalMcpServers` with each; (k) `mcp list`, `mcp get` and `mcp remove` of a server that policy withholds and of a managed server; (l) `disableDirectMcpSkills` set, run with an API key. Verify: manual: the fixtures exist, and the pull request names the image, the recording steps, the reference build used and its SHA-256.
- [ ] AC2 Given the lists of cases (a) to (c) and (g), then a server starts or is withheld, a denied entry wins over an allowed one, and the message and `system/init` entry of a withheld server equal the recording. The settings keys keep their names. Verify: a test at AS1 compares the fixtures, the managed ones inside the container.
- [ ] AC3 Given `managedMcpServers` and `managed-mcp.json` (cases (h), (i) and (j)), then those servers start as the recording says, and `mcp remove` of one prints `MCP server "<name>" is provided by your organization (managed settings) and cannot be removed locally.` with exit status 1, or the same text with the managed file named for `managed-mcp.json`, as case (k) records. Verify: a test at AS1 inside the container compares the fixtures.
- [ ] AC4 Given `mcp add` or `mcp add-json` of a name or entry that the lists refuse, then the run ends with the texts `Cannot add MCP server "<name>": server is explicitly blocked by enterprise policy` or `Cannot add MCP server "<name>": not allowed by enterprise policy`, and with `Cannot add MCP server: enterprise MCP configuration is active and has exclusive control over MCP servers` while `managed-mcp.json` exists, as case (d) and case (k) record, exit status 1 and no file changed. Verify: a test at AS1 compares the fixtures.
- [ ] AC5 Given `mcp list` and `mcp get` for a server that policy withholds, then the status line is the one case (k) records. Verify: a test at AS1 compares the fixture.
- [ ] AC6 Given `RYUZI_MCP_ALLOWLIST_ENV` set where the recording sets `CLAUDE_CODE_MCP_ALLOWLIST_ENV`, then the environment of a stdio server holds the names that case (e) records and no others. Given `disableLocalMcpServers` in a managed file, then a stdio server starts only as case (j) records. Verify: a test at AS1 compares the fixtures.
- [ ] AC7 Given `disableDirectMcpSkills` in a managed file and in a user file, then Ryuzi accepts the key without a settings warning and changes nothing else, as cases (f) and (l) record for the reference run with an API key. Verify: a test at AS1 compares the fixtures.
- [ ] AC8 No step of this ticket writes a folder or a registry key of the development machine. Verify: manual: the pull request shows each managed run inside the container with `--network none`, and a search of the new tests and scripts finds no Windows system folder path and no policy key.
- [ ] AC9 The ledger row of R31 in `ledger.md` has the state `delivered` with the new tests as proof and no gap, except a gap that names the Windows folder, which stays on static reading until a disposable Windows machine exists (ADR 0078). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, `system/init`, the requests of the mock Provider, the log of `tools/mcp-peer` (AS5) and the files left on disk. The managed cases run inside the container image of `f09-settings-and-policy/26`.

## Scope

Owns: mcp/managed-policy.
Touches shared: the write path of `mcp add` (`crates/ryuzi-engine/src/adapters/output/peers.rs`), which ticket 24 also changes.
Out of scope: `allowManagedMcpServersOnly` (f09/R30), permission rules (F09), the files `managed-settings.json` and `managed-settings.d` themselves (f09/R27), the Windows and macOS folders (no ADR fixes them), and what an MCP server's skills do.

## Open questions

- This ticket needs the container image and the managed settings source of `f09-settings-and-policy/26`, and the narrowing of `allowedMcpServers` by `f09-settings-and-policy/29`, which are tickets of another spec. The ticket set cannot hold an edge to another spec, so the order is the orchestrator's: the managed cases start after `f09-settings-and-policy/26` is done, and AC2 for `allowManagedMcpServersOnly` after `f09-settings-and-policy/29`. The ticket stays `draft` until the orchestrator confirms the order.
- Whether the key `disableDirectMcpSkills` needs an effect in Ryuzi. By static reading, the reference uses the skills of a directly connected server only for a claude.ai Pro, Max, Team or Enterprise account (`chunk-pnr7bygn.js`), so with an API key nothing changes. AC7 follows that. The answer is the spec owner's: see the question returned with this ticket.
