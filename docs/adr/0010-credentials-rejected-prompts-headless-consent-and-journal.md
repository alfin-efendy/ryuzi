# 0010. Prefer environment credentials, keep rejected first prompts, refuse headless transfers and fence the journal

- Status: accepted
- Date: 2026-12-06
- Decided by: under owner delegation
- Kind: parity and deliberate difference, given per part below.
- Deviates from reference: yes: an environment credential is never persisted, a failed first prompt stays in history, a headless history transfer is refused, a second writer of a Session is refused, and the journal is Ryuzi's own
- Spec: f04/R15; f04/R50; f06/R1; f06/R8; f06/R10; f04/R70; f06/R43
- Amends: none
- Amended by: 0027; 0062; 0100
- Superseded by: none

## Context

The acceptance spec left four inputs open: saved-versus-environment credential precedence, the result of a first prompt rejected before transport, headless consent, and the journal's writer fencing, unknown-outcome record and stale cursors. The [design](../specs/2026-12-17-product-parity/spec.md#routing-access-and-consent) proposed preferring the saved credential, pending confirmation. On a first interactive run with `ANTHROPIC_API_KEY` set, the comparator asks "Do you want to use this API key?" with "No (recommended)" focused. It shows the key's last 20 characters and records an approval as those 20 characters in its global state file ([first run](../../tests/fixtures/terminal/first-run-120x40.json)). Print mode uses the environment key without asking ([auth status with a key](../../tests/fixtures/access/auth-status-env-key.json)). By static reading, an interactive launch uses that key only once approved, and otherwise falls back to a stored key or helper.

## Decision

1. **Credentials: parity, with one deliberate difference.** An environment credential for a Provider takes precedence over the saved one, matching the comparator's custom-API-key approval prompt in interactive mode. There, a new environment key is used once approved, and a declined key leaves the saved credential in effect. It is never persisted ([ADR 0002](0002-user-bound-credentials.md)). Unlike the comparator, Ryuzi stores no part of the key, not even to remember the answer.
2. **First prompt rejected before transport: deliberate difference, with no comparator equivalent.** It stays in history as a failed Turn, with no request and no reroute.
3. **Headless consent: deliberate difference.** Headless modes cannot grant history consent. A run that would send existing history to a different Provider fails before dispatch, with exit 1 and a stderr message naming the destination. A consent channel in the control protocol is deferred to the history-transfer consent work (f04/R50).
4. **Journal: Ryuzi's own storage; the comparator's private format is not mirrored.** An exclusive writer holds a lock file with owner PID and nonce, created atomically, and takes over only after the owner is verified dead. Records are append-only JSONL, each with a checksum, flushed durably. An Action whose start was recorded without a result is reported as "outcome unknown" and never replayed. A cursor older than retained output returns an explicit gap marker and the first available cursor.

Rationale: an environment credential is an explicit choice for this process, and the approval prompt keeps a stray variable from switching accounts silently. Storing part of a key would copy a secret to disk. Headless runs have no channel bound to the Session, revision and destination, so they cannot give the consent [ADR 0001](0001-parity-contract.md) requires. A journal that cannot fence a stale writer or tell a missing result from a failed one would replay effects.

**Amended 2026-12-16 (see 0062).** Part 4's journal stamps each reasoning block a Provider returns with its origin, the Provider and account identifier, when the reply arrives, and a block is sent only to that origin. The journal's reasoning block gains only the optional `origin` member; the earlier form without it is still read, and the record kinds are unchanged. A block without an origin, held only by journals of earlier development builds, stays in the journal and the transcript and is never sent, counted or compacted, whatever the destination; a message left without any block is left out of the request. Part 3 is unchanged: a refused or limited Combo target is passed over only to targets the history may go to, and never lets history reach a destination it has not reached without consent.

**Amended 2026-12-27 (sub-agents on another Provider, ADR 0100).** Part 3 stays for headless modes, a sub-agent's Model of another Provider included. In the shell a person can let this Session's sub-agents go to another connected Provider. That yes is for the sub-agents' own conversations: the main conversation's history still needs its own consent.

**Amended 2027-01-01 (another account of the same Provider).** Part 3 is about a different Provider, and it stays. For a conversation that goes on with another account or key of the same Provider, the run also stops before it sends anything, and `--allow-account-switch`, `--fork-session` and `RYUZI_DISABLE_ACCOUNT_DIALOG` are an explicit yes, as in the reference since 2.1.341. They never cover a different Provider or another base URL. In the shell the question offers to leave, to change the sign-in, to go on in a copy, and to go on with or without being asked again. Kind: parity.

**Amended 2027-01-01 (a journal that cannot be written).** Part 4 keeps one writer, the lock and the unknown outcome. When a record cannot be written because of the file system, the Turn goes on as the comparator's does: the prompt is sent, and the Client warns at the first failed save. A record that failed is written before the next one once the journal can be written again. An Action whose start could not be recorded still runs, and a later reopen cannot tell its outcome; the warning is the sign of it. A writer that lost its lock to another live process still sends nothing. Kind: parity (product-parity/D3; the comparator's 2.1.340, 2.1.352 and 2.1.354).

## Options not chosen

None recorded.

## Consequences

- The design's proposal to prefer the saved credential is superseded. How Ryuzi remembers an approval without storing the key is settled by the entry that implements the prompt.
- A failed first Turn leaves the selection unchanged; the user retries explicitly.
- A refused headless transfer sends nothing and leaves the selection unchanged. The stderr wording is Ryuzi's own.
- A torn final record fails its checksum and is reported as a damaged tail; the valid prefix is kept ([design](../specs/2026-12-17-product-parity/spec.md#data-recovery-and-trust)).
- A fork's copied records and their `requestSessionId` follow the comparator's format ([ADR 0027](0027-record-fork-ancestry-as-the-comparator-does.md)). The rest of part 4 is unchanged.
- The open inputs in the acceptance spec and the M3 journal note in the delivery map are settled.
- Owner edit, 2026-12-12, under delegation: the owner review of the session recovery work's second writer (wave 9 report) settles how part 4's exclusive writer treats a second writer. Kind: deliberate difference.
  - **A second writer is refused; it does not wait.** A print or interactive launch that would write a Session whose lock names a live owner sends no request, appends nothing, writes nothing to stdout and exits 1. It writes one stderr line in Ryuzi's own wording: `Error: Session {id} is open in another Ryuzi process ({pid}). Wait for it to finish, or continue in that process.`
  - [Concurrent writers](../../tests/fixtures/sessions/print-concurrent-writers.json) (evidence `b45d879a-9339-44bd-82d9-b6be0d546177`) records the comparator's behavior, which Ryuzi does not follow: both processes write, and the Session silently gets two branches, one of which is never sent again.
  - Rationale: the [product design](../specs/2026-12-17-product-parity/spec.md#product-rules) gives a Session one writing owner at a time, and says that a run with no decision channel fails instead of waiting without a limit. An interactive owner can hold the lock for hours, so no wait has a bound to justify it. Writing both would lose a Turn's context without telling the user.
  - Two points stay unverified in the clearance record of the session recovery work, each with an unchecked item in ticket 27. First, the shell's refusal for `--continue` and `--resume` is read from code only, and needs a test. Second, its order against the trust dialog: on `main` the refusal comes before the console opens, while the [interaction contract](../specs/2026-12-18-f01-cli-and-print/research/interaction-contract.md#entry-and-presentation) evaluates trust before a Session is resumed. The refusal takes the place where the comparator reports, in interactive mode, a Session it cannot resume. The session lifecycle run measures `--resume` of an ID that does not exist, in a trusted and in an untrusted Workspace. Until that fixture exists, `main`'s order stays.

## Evidence

Source: D8 in the wave 1 and wave 2 reports.
