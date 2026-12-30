# 0048. Announce a changed working directory with the comparator's environment update

- Status: accepted
- Date: 2026-12-12
- Decided by: under owner delegation, as an owner ruling
- Kind: parity, kept in Ryuzi's own journal ([ADR 0010](0010-credentials-rejected-prompts-headless-consent-and-journal.md), part 4). The update text is a short functional message, which [ADR 0025](0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md) keeps in the comparator's wording.
- Deviates from reference: no
- Spec: f07/R22; f07/R48
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Source: D47 (its first part) and D48 in the wave 9 report.

Lane TIP-tools (evidence `a75c6c38-89e8-4545-ad7d-9918c8819caf`, a regression check of the wave 9 tip at `4443b2d`) found two messages that the comparator sends when a Session's working directories change:

- **A Session reopened in another directory.** In step 7 of [print resume](../../tests/fixtures/sessions/print-resume.json), run from `ws-b` on a Session made in `ws-a`, the comparator keeps the Session's first environment message (` - Primary working directory: {ws-a}`). It appends a last message, `# Environment update` with ` - Primary working directory: {ws-b} (was {ws-a})`, which takes the cache marker. The fixture records only that such a note is sent ("bundled wording, not recorded") and that the session file gains an `environment` attachment naming the change. Ryuzi names `ws-b` in its environment message and appends nothing (the reopen-paths clearance, `narrowed.directoryChange`; the environment-context clearance, `narrowed.resumeFromAnotherDirectory`).
- **A folder granted for the Session.** In the digits case, after choice 2 for `mkdir m2` grants the working directory itself, the comparator's next request ends with `# Environment update`, ` - Additional working directories added:` and `  - {ws}`, with the cache marker. [Digits, Shift+Tab and the mode cycle](../../tests/fixtures/authorization/prompt-digits-and-mode-cycle-120x40.json) records the grant (`digit2`) but not that request's content. At that check, Ryuzi sent this message for a new working directory (`directories_added` in `crates/ryuzi-engine/src/application/tools/judgement.rs`) and omitted it for the primary directory.

## Decision

**A Session reopened in another directory: parity.** When a reopen's working directory differs from the one the Session's recorded environment names, Ryuzi sends the Session's first environment message unchanged. It then appends the comparator's update message, in the comparator's place and with its cache marker, and journals it. The journal gains Ryuzi record kinds for the Session's environment at creation and for each update; their format is Ryuzi's own (ADR 0010, part 4).

- The contract is print-resume's step 7 once the session-lifecycle characterization records the text, its place, whether later requests and later reopens keep it, and what other changed fields add.
- Until a fixture records it, no implementation clears it ([ADR 0029](0029-clear-a-ticket-on-its-own-prerequisites.md)).

**A folder granted for the Session: parity.** After choice 2 of a permission prompt grants a folder, the next request carries, after the `tool_result`, the message `# Environment update`, ` - Additional working directories added:`, `  - {folder}`, with the comparator's cache marker. Announce the first insertion into the Session's additional-directory list, including the first grant of the primary directory, and emit no update for an existing entry.

- [Grants outside and repeated grants](../../tests/fixtures/authorization/grant-outside-and-repeat-120x40.json) records first grants, including a child of a granted folder, and the absence of an update or environment record for repeat and `--add-dir` entries.
- [The grant update request](../../tests/fixtures/authorization/grant-update-request-120x40.json) records the update after the result with the cache marker, and its place as a plain string in later requests.

Rationale: the model must be told that the directory changed, and the cached prefix survives only if the first environment message stays as it was sent. The ticket that approves or denies a particular action already sends the comparator's update text for a new folder. No accepted principle (identity, a hosted service, secrets, project-owned assets) supports a difference.

## Options not chosen

None recorded.

## Consequences

- The ticket that recovers a Session without repeating an action delivers the reopen's update and the journal's environment records. Its Delivery item waits for the session-lifecycle characterization's fixture.
- The ticket that approves or denies a particular action delivers the grant's update on first insertion. The regression check is due under that ticket.
- The sentence that the update message is "a kind Ryuzi does not send" is restated in the clearances of the interactive prompts, the reopen paths and the environment context. `directories_added` already sends it for a new folder.
- The register's print-resume and digits rows point here.

## Evidence

None recorded.
