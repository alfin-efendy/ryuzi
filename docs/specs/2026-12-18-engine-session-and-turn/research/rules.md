# Rules that constrain the one-engine refactor

Repo: docs-arch clone, main 53dd4a4c. Paths are repository paths.

## What the refactor must not change

- **Behavior.** ADR 0063 (`docs/adr/0063-...md` (line 43)): each step "preserves behavior and must pass the same unchanged test suites". Order: crate split (landed, 2b4e1a28), split large files, Session assembly into the engine, then the Turn driver. AGENTS.md:8: same behavior before and after.
- **1:1 parity.** ADR 0063:31, ADR 0001:19: no wire protocol of Ryuzi's own; later clients use the comparator's stream-json control messages.
- **Client capabilities** (ADR 0063:25): permission question, user question, plan approval and sign-in are declared separately. Print mode leaves a permission question unanswered and never offers the question tool. f11 spec:138 cites this.
- **Synchronous engine** (ADR 0063:27,39): no async runtime, one owner thread per Session, channels. The shell's `stop_turn` interrupt survives (:45).
- **Layers** (ADR 0074:19; root spec:372-381): domain and application hold no screen, HTTP or credentials; `apps/cli/src/main.rs` makes no domain decisions. Two crates, no server crate (ADR 0063:29).
- **Consent**: Turn destination pinned at submit; history dispatch rule (root spec, "Routing, access and consent").
- **ADR 0072:29**: Stop hooks of the launching Turn run after queued sub-agents.
- **Build commit**: ADR 0012 and `apps/cli/build.rs` (line 11,60), tested in `apps/cli/tests/cli_root.rs` (line 148).

## Drift between documents and code

- ADR 0063:19 says the shell's `run_turn` "supplies no tool hooks". Code: `apps/cli/src/adapters/input/tui/tool_hooks.rs` (line 217-244) passes `hooks?.before` to `run_with_hooks` and runs Stop. f10 `research/interaction-contract.md:11` says the shell runs tool hooks, while f10 ticket 16 says "The shell runs no hook". Re-measure before the spec relies on the ADR's drift claim.
- ADR 0063:44 says build.rs uses the package's parent as ceiling "today"; `build.rs` already uses the workspace root.
- GLOSSARY.md defines Session (:23), Turn (:37), Provider (:7), Model (:11) and Observer (:49). "Client" has no entry.

## Documents that cite paths a move would break

- ADR 0063:17,45; ADR 0062:89 (`print.rs`); ADR 0069:33 (`conversation.rs`); ADR 0072:29; ADR 0052.
- `CONTRIBUTING.md` (line 31,33) (`main.rs`); :39 says to update the layer section with the move.
- Root spec:381 (`main.rs` row).
- 10 of 15 family ledgers cite paths under `apps/cli/src/adapters/input/tui` or `apps/cli/src/adapters/input/print` (109 rows, `grep -c`); 34 spec, ticket and research files do too.
- Check 2 requires each `file::fn` proof to exist (`tools/docs-check/src/check.rs` (line 177-196)). Moving a test function fails `make docs-check` unless its ledger row moves too.

## docs-check on a folder that is not a family

- A family id is `fNN-...` (`repo.rs:23-26`). Checks 2, 3, 7 loop over families only (`check.rs:37`, `index.rs:14`): no ledger, surface or index check.
- Check 4 reads every `.md` under `docs/` (`paths.rs:13`). A backticked path that starts with a top-level entry must exist (`:82-90`); text with `<`, `*`, `...` or a space is skipped (`:63,76`). A path of a file not yet written fails unless written with `<...>`.
- Check 5: ADRs need nine lines and five sections (`adr.rs:8-26`); next free number 0077. Check 6: the old ids (the pattern in the root spec's Constraints) and old paths are flagged in all tracked files (`oldids.rs:97-120`).
- `.agent-work/` is gitignored (`.gitignore` (line 4)); copy cited notes into the spec's `research/`.

## What a spec here contains

From `spec-format.md` and root spec:92-114:

- Folder `docs/specs/<YYYY-MM-DD>-<spec_id>/`: `spec.md`, `research/`, `tickets/` (to-ticket). Approved only through `spec.mjs approve` after the owner's yes (root spec:114).
- Front matter (`spec-format.md:54-69`): title, spec_id, status, size, created, approved, approved_digest, language (`id`, root spec:91), published, tickets, tracker, tracker_epic.
- Ids R, SC defined once in bold (`:101`), Given/When/Then under requirements.
- Sections in order (`:126-143`): Summary, Intent and success, Goals, Requirements, Current state, Constraints, Approaches, Design, Behaviour and errors, Testing decisions, Rollout, Decision log (`user` or `agent's call`), Left to the builder, Out of scope, Open questions, Links.
- No file paths with line numbers (`:158`). English; glossary terms (AGENTS.md:26). New decisions go in an ADR (AGENTS.md:35).
