---
id: f11-peer-and-control-protocols/00
type: epic
title: "Cut the open work of F11 Peer and control protocols into tickets"
status: in-progress
approved: "2026-12-25 by alfin-efendy"
approved_digest: "sha256:cb811c02782485322f5f868304b5c304892496cea7f86d61e9b1e434c1ad5ea9"
spec: docs/specs/2026-12-18-f11-peer-and-control-protocols/spec.md
spec_digest: "sha256:229edde8b488785610b67ae07872e7ddfcd0e3b692acc4582d935aa39b8f2963"
method: flow
tracker: local
tracker_container: ""
tracker_key: ""
tracker_url: ""
---

# 00: Cut the open work of F11 Peer and control protocols into tickets

## Outcome

An agent finds, for each open requirement of F11, one ticket that builds it, for each delivered requirement the record that it is done, and for each deferred requirement the draft story that holds it. Demo path: `tickets.mjs plan --list` on this folder shows every requirement that is not withdrawn covered.

## Why

The open work of the family, cut from its approved spec. Spec: f11-peer-and-control-protocols Summary, Requirements. Plan: docs-restructure-parity-audit R15.

## Success criteria

- SC1: an agent picks any row of `research/surface.md` and finds its requirement, and for an `in` requirement its state, proof or gap, and ticket (ticket 01 for a delivered row, the ticket of the ledger's cell for an open one).
- SC2: `spec.mjs check` and `make docs-check` pass for this folder (ticket 01).

## Binding constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- Protocol keys and shapes stay as the reference writes them; only values that name the product change (ADR 0037). MCP over HTTP and its sign-in state follow ADR 0050.
- A control reply carries the `request_id` of the request it answers, and a request that a client cannot answer ends with the recorded non-interactive outcome (ADR 0063, "What a client can answer").

## Plan

| Wave | Ticket | Type | Blocked by | Size | Risk | Gate |
|---|---|---|---|---|---|---|
| 1 | 01 Delivered before this plan | task | none | XS | low | review |
| 1 | 02 Control messages: each request gets one correlated reply | story | none | M | medium | review |
| 1 | 03 --mcp-config takes JSON strings, several sources and every entry field | story | none | M | medium | review |
| 1 | 04 Plugin servers are listed in the order the reference lists them | story | none | S | low | review |
| 1 | 05 One dialog asks about several waiting project servers | story | none | S | low | review |
| 1 | 06 The stdio client fault fixture is compared by a test | story | none | S | low | review |
| 1 | 12 MCP timeouts, batches, waits and retries follow their variables | story | none | M | medium | review |
| 1 | 15 Server tools keep the description cap and the discovery variables | story | none | M | medium | review |
| 1 | 16 Escape during a slow MCP call matches its recording | story | none | S | low | review |
| 1 | 17 The MCP resource tools list and read a server's resources | story | none | M | low | review |
| 1 | 18 RefreshMcpTools lists a server's tools again | story | none | S | low | review |
| 1 | 26 mcp list and mcp get check and print servers | story | none | M | low | review |
| 1 | 28 mcp reset-project-choices forgets the approvals | story | none | S | low | review |
| 1 | 30 mcp serve runs an MCP server over stdio | story | none | M | medium | review |
| 1 | 44 A programmatic client names itself in the request headers | story | none | S | low | review |
| 1 | 45 Hosts, hosted services and further platforms for the peer protocols | story | none | M | low | review |
| 1 | 48 Every picture in a server's result reaches the Model | bug | none | M | medium | review |
| 2 | 07 The streamable-http type and the HTTP fixtures match | story | 03 | M | medium | review |
| 2 | 08 A legacy SSE server is spoken to | story | 03 | M | medium | review |
| 2 | 09 A WebSocket server is spoken to | story | 03 | M | medium | review |
| 2 | 13 A server's elicitation is put to the user or the client | story | 02 | M | medium | review |
| 2 | 14 A large or image tool result is saved and named | story | 48 | M | low | review |
| 2 | 20 A server that answers 401 gets a registration, a callback and a token | story | 03 | M | high | review |
| 2 | 29 Managed policy decides which tool servers may run | story | 26 | M | medium | review |
| 2 | 31 mcp serve over HTTP and its --result-format | story | 30 | S | medium | review |
| 2 | 32 initialize registers the client and answers with the Session's facts | story | 02, 03 | M | medium | review |
| 2 | 33 interrupt stops the running Turn | story | 02 | S | medium | review |
| 2 | 34 The client answers permission questions and sets the permission mode | story | 02 | M | high | review |
| 2 | 36 The client changes the Model and thinking budget and lists Models | story | 02 | S | low | review |
| 2 | 39 The client reads and writes settings over the control protocol | story | 02 | S | medium | review |
| 2 | 40 The client reloads plugins and changes roots and folders | story | 02 | S | low | review |
| 2 | 41 The client drives the Session over the control protocol | story | 02 | M | medium | review |
| 2 | 42 The client controls tasks over the control protocol | story | 02 | S | medium | review |
| 2 | 43 claude_authenticate signs the run in to a Claude account | story | 02 | M | high | review |
| 2 | 46 mcp serve runs the listed tools beyond Read as recorded | story | 30 | M | high | review |
| 3 | 10 headersHelper adds headers with the recorded environment | story | 03, 08, 09 | M | medium | review |
| 3 | 11 MCP HTTP and SSE connections follow the proxy variables | story | 08 | M | medium | review |
| 3 | 19 The /mcp panel reconnects, enables, disables and authenticates | story | 20 | M | medium | review |
| 3 | 21 A server's sign-in is refreshed and kept in a protected store | story | 20 | M | high | review |
| 3 | 35 hook_callback calls the hooks the client registered | story | 32 | S | medium | review |
| 3 | 38 Servers the client hosts exchange mcp_message | story | 32 | M | medium | review |
| 3 | 47 mcp serve runs the ten tools other families build as recorded | story | 46 | M | high | review |
| 4 | 22 mcp login and mcp logout sign a server in and out | story | 21 | S | medium | review |
| 4 | 23 mcp xaa manages an identity provider connection | story | 21 | M | medium | review |
| 4 | 24 mcp add takes its environment, headers and sign-in options | story | 21 | M | low | review |
| 4 | 25 mcp add-json adds a server from JSON or stdin | story | 03, 21, 29 | S | low | review |
| 4 | 27 mcp remove takes -s | story | 21 | S | low | review |
| 4 | 37 The client controls tool servers over the control protocol | story | 02, 21 | M | medium | review |

4 waves; at most 18 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 03 |
| R2 | 01 |
| R3 | 04 |
| R4 | 05 |
| R5 | 01 |
| R6 | 06 |
| R7 | 07 |
| R8 | 08 |
| R9 | 09 |
| R10 | 10 |
| R11 | 11 |
| R12 | 12 |
| R13 | 01 |
| R14 | 01 |
| R15 | 13 |
| R16 | 14, 48 |
| R17 | 15 |
| R18 | 16 |
| R19 | 17 |
| R20 | 18 |
| R21 | 19 |
| R22 | 20, 21 |
| R23 | 22 |
| R24 | 23 |
| R25 | 24 |
| R26 | 25 |
| R27 | 26 |
| R28 | 27 |
| R29 | 28 |
| R30 | 45 |
| R31 | 29 |
| R32 | 45 |
| R34 | 45 |
| R35 | 45 |
| R36 | 30, 46, 47 |
| R37 | 31 |
| R38 | 45 |
| R40 | 02 |
| R41 | 32 |
| R42 | 33 |
| R43 | 34 |
| R44 | 35 |
| R45 | 36 |
| R46 | 37 |
| R47 | 38 |
| R48 | 39 |
| R49 | 40 |
| R50 | 41 |
| R51 | 42 |
| R52 | 43 |
| R53 | 45 |
| R54 | 44 |
| R55 | 45 |
| R56 | 45 |
| R57 | 45 |
| R58 | 45 |
| SC1 | 01 |
| SC2 | 01 |

## Risks and gates

- The control protocol tickets (32 to 34, 36, 37 and 39 to 43) and 13 wait for 02, which builds the envelope every request and reply uses: its correlation by `request_id` is the one thing they share. 35 and 38 wait for 32 as well, because `hook_callback` and the `sdk` servers are registered at `initialize`.
- 20 and 21 cut the one sign-in row R22 in two, because one ticket for registration, callback, exchange, refresh and the store would be larger than M. The sign-in is risk high: it writes a token to the protected store (ADR 0050). 22 and 23 wait for 21.
- 46 was added after 30 was done: 30's criteria compare one recorded Read call, and `mcp serve` lists 23 more tools that it does not run. 46 records the comparator running each of them and makes Ryuzi run the 13 that Ryuzi already builds. The other ten wait for the tickets that build them in F08 and F12, so R36 stays `partial` after 46 until those land. 46 is risk high because a client's call runs commands and writes files through the server. Agent's call: 46 waits for 30 because both own `mcp/serve-stdio`, and it has no edge to 31.
- 47 holds the rest of R36: `mcp serve` runs the ten tools that 46 leaves, each once its own family builds it (f08-actions-and-tools/21, and f12-background-and-delegated-work/09, 25, 30, 33 and 34). `blocked_by` names only tickets of this set, so 47 waits for 46 by an edge and stays draft until those six tickets are done. Agent's call: 47 is risk high, as 46 is, because Workflow runs scripts and EnterWorktree changes the repository through the server.
- 31 waits for 30: HTTP serving reuses the server of the stdio ticket. 07 to 10 wait for 03, which reads the entry fields they use, and 11 waits for 08, because the proxy rules apply to the SSE client.
- The tickets whose first criterion records the reference ("is recorded as a fixture") need the pinned reference build and the measuring rules of `AGENTS.md`. They run in a worktree, because the reference lies outside the repository. A live run that uses a sign-in needs the owner's go-ahead; 20 to 23 and 43 use a fresh profile, a script in place of a browser and a disposable account in place of a real one. Recordings that need a network address use loopback addresses only.
- 34 and 43 are risk high because a reply there decides a permission or signs a run in. The other tickets of risk medium (02, 03, 07 to 13, 15, 19, 22, 23, 29 to 33, 35, 37 to 39, 41 and 42) change the one reader of the stream or the one MCP client that other tickets also touch.
- The set has 42 tickets that are not done, of which 45 and 47 stay draft. Most have no edge, so waves 1 and 2 are wide: the owner caps how many run at once by how many changes they can review. Agent's call: start with the tickets that need no recording of the reference (03, 04, 06, 16, 24, 26, 27), then 02 and the control tickets in number order.
- 45 stays draft: R30 is deferred to the further platforms phase, and R32, R34, R35, R38, R53 and R55 to R58 to the server and web-app phase, and the specs of those phases do not exist yet.
- Agent's calls: 01 also covers SC1 and SC2, which hold before the plan. The control subtypes are cut by the rows of the spec (R40 to R52), as its decision D2 groups them. The tickets that are not chained have no edge, because a merge conflict is a few lines; the owner may chain them instead.

## Out of scope

- The stream-json record shapes and the message subtypes (F01).
- The permission prompts of tool-server tools and `--permission-prompt-tool` (F08); permission rules, managed-only locks and workspace trust (F09).
- A server's prompts as slash commands (F03), plugins' servers and hook events (F10), background MCP tasks (F12).
- Building any deferred row: the server and web-app phase and the further platforms phase.
