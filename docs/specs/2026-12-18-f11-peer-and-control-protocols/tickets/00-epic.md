---
id: f11-peer-and-control-protocols/00
type: epic
title: "Cut the open work of F11 Peer and control protocols into tickets"
status: in-progress
approved: "2027-01-02 by alfin-efendy"
approved_digest: "sha256:817cbd136db36c9b50665519a2a852dc57850c0087ef6203f7157c455286794a"
spec: docs/specs/2026-12-18-f11-peer-and-control-protocols/spec.md
spec_digest: "sha256:add57157d6438b18b4b34ac9dfd9753817f4cb49b9cf5467256c10f14e3d5f61"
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
| 1 | 04 Plugin servers are listed in the order the reference lists them | story | none | M | low | review |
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
| 1 | 45 Hosts, hosted services, further platforms and server events for the peer protocols | story | none | M | low | review |
| 1 | 48 Every picture in a server's result reaches the Model | bug | none | M | medium | review |
| 1 | 49 A change of a server's tools is never missed | story | none | M | medium | review |
| 1 | 50 An HTTP server survives a restart, a refused set-up message and a bad answer | bug | none | M | medium | review |
| 1 | 51 A local server keeps working beside a malformed tool and a program it starts | bug | none | S | medium | review |
| 1 | 52 A failed result keeps its pictures, and a tool can raise the limit of its result | story | none | M | medium | review |
| 1 | 61 Skills that a tool server offers are listed and loaded | story | none | M | medium | review |
| 1 | 62 mcp serve starts in a folder that is not trusted and takes its options | story | none | S | medium | review |
| 2 | 07 The streamable-http type and the HTTP fixtures match | story | 03 | M | medium | review |
| 2 | 08 A legacy SSE server is spoken to | story | 03 | M | medium | review |
| 2 | 09 A WebSocket server is spoken to | story | 03 | M | medium | review |
| 2 | 13 A server's elicitation is put to the user or the client | story | 02 | M | medium | review |
| 2 | 14 A large or image tool result is saved and named | story | 48 | M | low | review |
| 2 | 20 A server that answers 401 gets a registration, a callback and a token | story | 03 | M | high | review |
| 2 | 29 Managed policy decides which tool servers may run | story | 26, 61 | M | medium | review |
| 2 | 32 initialize registers the client and answers with the Session's facts | story | 02, 03 | M | medium | review |
| 2 | 33 interrupt stops the running Turn | story | 02 | S | medium | review |
| 2 | 34 The client answers permission questions and sets the permission mode | story | 02 | M | high | review |
| 2 | 36 The client changes the Model, thinking and proactivity and lists Models | story | 02 | S | low | review |
| 2 | 39 The client reads and writes settings over the control protocol | story | 02 | S | medium | review |
| 2 | 41 The client rewinds files and asks a side question | story | 02 | S | medium | review |
| 2 | 42 The client controls tasks over the control protocol | story | 02 | S | medium | review |
| 2 | 43 claude_authenticate signs the run in to a Claude account | story | 02 | M | high | review |
| 2 | 46 mcp serve runs the listed tools beyond Read as recorded | story | 30 | M | high | review |
| 2 | 53 A server or a tool says how its tools are offered and approved | story | 03 | M | medium | review |
| 2 | 64 The client reloads skills and adds a working root | story | 02 | S | low | review |
| 2 | 65 The client names the Session, reads its facts and ends it | story | 02 | M | medium | review |
| 3 | 10 headersHelper adds headers with the recorded environment | story | 03, 08, 09 | M | medium | review |
| 3 | 11 MCP HTTP and SSE connections follow the proxy variables | story | 08 | M | medium | review |
| 3 | 19 The /mcp panel reconnects, enables, disables and authenticates | story | 20 | M | medium | review |
| 3 | 21 A server's sign-in is refreshed and kept in a protected store | story | 20 | M | high | review |
| 3 | 35 hook_callback calls the hooks the client registered | story | 32 | S | medium | review |
| 3 | 38 Servers the client hosts exchange mcp_message | story | 32 | M | medium | review |
| 3 | 40 The client reloads plugins and output styles and moves the Session to another folder | story | 02, 64 | S | low | review |
| 3 | 47 mcp serve runs the ten tools other families build as recorded | story | 46 | M | high | review |
| 3 | 54 The client's answer to a permission question saves rules, changes the input or ends the Turn | story | 34 | M | high | review |
| 3 | 55 A sign-in copes with the addresses, scopes and pages that real servers answer with | story | 20 | M | high | review |
| 3 | 56 The sign-in tools sign a server in from the conversation | story | 20 | S | high | review |
| 3 | 60 A question inside a call's answer is asked, and a form outlives a reconnect | story | 13 | M | medium | review |
| 3 | 66 The client sees and changes what waits behind a Turn | story | 33 | S | medium | review |
| 4 | 22 mcp login and mcp logout sign a server in and out | story | 21 | M | medium | review |
| 4 | 24 mcp add takes its environment, headers and sign-in options | story | 21 | M | low | review |
| 4 | 25 mcp add-json adds a server from JSON or stdin | story | 03, 21, 29 | S | low | review |
| 4 | 27 mcp remove takes -s | story | 21 | S | low | review |
| 4 | 37 The client controls tool servers over the control protocol | story | 02, 21 | M | medium | review |
| 4 | 57 A call that needs a sign-in asks whether to sign in now | story | 21 | M | high | review |
| 4 | 58 /mcp renews and clears a sign-in and shows the project's waiting servers | story | 19, 21, 55 | M | medium | review |
| 4 | 59 mcp list and mcp get name every state of a server and hide its secrets | story | 26, 55 | M | medium | review |

4 waves; at most 23 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 03 |
| R2 | 01 |
| R3 | 04 |
| R4 | 05 |
| R5 | 01 |
| R6 | 06, 51 |
| R7 | 07, 50 |
| R8 | 08 |
| R9 | 09 |
| R10 | 10 |
| R11 | 11 |
| R12 | 12 |
| R13 | 01, 49 |
| R14 | 01 |
| R15 | 13, 60 |
| R16 | 14, 48, 52 |
| R17 | 04, 15, 53 |
| R18 | 16 |
| R19 | 17 |
| R20 | 18 |
| R21 | 19, 58 |
| R22 | 20, 21, 55, 56 |
| R23 | 22 |
| R25 | 24 |
| R26 | 25 |
| R27 | 26, 59 |
| R28 | 27 |
| R29 | 28 |
| R30 | 45 |
| R31 | 29 |
| R32 | 45 |
| R34 | 45 |
| R35 | 45 |
| R36 | 30, 46, 47, 62 |
| R40 | 02 |
| R41 | 32 |
| R42 | 33, 66 |
| R43 | 34, 54 |
| R44 | 35 |
| R45 | 36 |
| R46 | 37 |
| R47 | 38 |
| R48 | 39 |
| R49 | 40, 64 |
| R50 | 41, 65, 66 |
| R51 | 42 |
| R52 | 43 |
| R53 | 45 |
| R54 | 44 |
| R55 | 45 |
| R56 | 45 |
| R57 | 45 |
| R58 | 45 |
| R60 | 57 |
| R61 | 61 |
| R62 | 45 |
| SC1 | 01 |
| SC2 | 01 |

## Risks and gates

- The control protocol tickets (32 to 34, 36, 37, 39 to 43, 64 and 65) and 13 wait for 02, which builds the envelope every request and reply uses: its correlation by `request_id` is the one thing they share. 35 and 38 wait for 32 as well, because `hook_callback` and the `sdk` servers are registered at `initialize`. 54 waits for 34, whose question it answers in the forms that 34 leaves out, and 60 waits for 13 for the same reason. 66 waits for 33, whose reply it fills with the messages that wait, and 40 for 64, whose reload step it uses.
- 40 and 41 hold only requests whose effect other specs build, and name those tickets. What Ryuzi can do today is in 64, 65 and 66 (f11 D22).
- 20, 21, 55 and 56 cut the one sign-in row R22 in four, because one ticket for all of it would be larger than M: 20 signs in once, 21 stores, refreshes and revokes, 55 copes with what real servers answer, and 56 gives the sign-in to the Model. The sign-in is risk high: it writes a token to the protected store (ADR 0050). 22, 57 and 58 wait for 21.
- 46 was added after 30 was done: 30's criteria compare one recorded Read call, and `mcp serve` lists 23 more tools that it does not run. 46 records the comparator running each of them and makes Ryuzi run 13 of them. The other ten are ticket 47's, so R36 stays `partial` after 46. 46 is risk high because a client's call runs commands and writes files through the server. Agent's call: 46 waits for 30 because both own `mcp/serve-stdio`, and it has no edge to 31.
- 47 holds the rest of R36: `mcp serve` runs the ten tools that 46 leaves. F12 has built nine of them, so 47 waits for 46 alone; its AC1 says what holds while f08-actions-and-tools/21, which builds ReportFindings, is open. Agent's call: 47 is risk high, as 46 is, because Workflow runs scripts and EnterWorktree changes the repository through the server.
- 31 is cancelled, because its requirement R37 is withdrawn (f11 D13), 23, because the reference removed XAA (f11 D14), and 63, because the events of a tool server are deferred until after the first release (f11 D18). 07 to 10 wait for 03, which reads the entry fields they use, and 11 waits for 08, because the proxy rules apply to the SSE client.
- The tickets whose first criterion records the reference ("is recorded as a fixture") need the pinned reference build and the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. They run in a worktree, because the reference lies outside the repository. A live run that uses a sign-in needs the owner's go-ahead; 20 to 22, 43 and 55 to 58 use a fresh profile, a script in place of a browser and a disposable account in place of a real one. Recordings that need a network address use loopback addresses only.
- 34, 43 and 54 are risk high because a reply there decides a permission or signs a run in, and 55 to 57 because they sign a server in. The tickets of risk medium change the one reader of the stream or the one MCP client that other tickets also touch.
- 49 to 52 mend faults and older rules that the changelog of 2.1.358 names in what this family had delivered (R6, R7, R13, R16). They have no edge. Do them before 07 to 09 where there is a choice, because those add transports to the same client. 29 waits for 61 too, because its policy turns off the skills that 61 builds.
- 61 offers the skills of a tool server for every Provider, where the reference leaves third-party Providers out unless an administrator turns them on (f11 D16, ADR 0106).
- The set has 56 tickets that are neither done nor cancelled. 29, 40 and 41 are drafts until tickets of other specs are done, and 45 until the specs of its phases exist. No ticket waits for the owner. Most have no edge, so waves 1 and 2 are wide: the owner caps how many run at once by how many changes they can review. Agent's call: start with 03 and 26, on which others wait, then 02 and the control tickets in number order.
- 45 stays draft: R30 is deferred to the further platforms phase, R32, R34, R35, R53 and R55 to R58 to the server and web-app phase, and R62 until after the first release, and the specs of those phases do not exist yet.
- Agent's calls: 01 also covers SC1 and SC2, which hold before the plan. The control subtypes are cut by the rows of the spec (R40 to R52), as its decision D2 groups them. The tickets that are not chained have no edge, because a merge conflict is a few lines; the owner may chain them instead.

## Out of scope

- The stream-json record shapes and the message subtypes (F01).
- The permission prompts of tool-server tools and `--permission-prompt-tool` (F08); permission rules, managed-only locks and workspace trust (F09).
- A server's prompts as slash commands (F03), plugins' servers and hook events (F10), background MCP tasks (F12).
- Building any deferred row: the server and web-app phase, the further platforms phase and the phase after the first release.
