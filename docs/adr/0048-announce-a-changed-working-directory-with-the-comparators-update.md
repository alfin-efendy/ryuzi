# Announce a changed working directory with the comparator's environment update

Accepted 2026-12-12 under owner delegation, as an owner ruling. Source: D47 (its first part) and D48 in the [wave 9 report](../../.scratch/full-product/waves/w9.md#decisions). Kind: parity, kept in Ryuzi's own journal ([ADR 0010](0010-credentials-rejected-prompts-headless-consent-and-journal.md), part 4). The update text is a short functional message, which [ADR 0025](0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md) keeps in the comparator's wording.

Lane TIP-tools (evidence `a75c6c38-89e8-4545-ad7d-9918c8819caf`, a regression check of the wave 9 tip at `4443b2d`) found two messages that the comparator sends when a Session's working directories change:

- **A Session reopened in another directory.** In step 7 of [print resume](../../fixtures/sessions/print-resume.json), run from `ws-b` on a Session made in `ws-a`, the comparator keeps the Session's first environment message (` - Primary working directory: {ws-a}`). It appends a last message, `# Environment update` with ` - Primary working directory: {ws-b} (was {ws-a})`, which takes the cache marker. The fixture records only that such a note is sent ("bundled wording, not recorded") and that the session file gains an `environment` attachment naming the change. Ryuzi names `ws-b` in its environment message and appends nothing ([P13-reopen-paths.json](../../.scratch/full-product/clearances/P13-reopen-paths.json), `narrowed.directoryChange`; [P16-environment-context.json](../../.scratch/full-product/clearances/P16-environment-context.json), `narrowed.resumeFromAnotherDirectory`).
- **A folder granted for the Session.** In the digits case, after choice 2 for `mkdir m2` grants the working directory itself, the comparator's next request ends with `# Environment update`, ` - Additional working directories added:` and `  - {ws}`, with the cache marker. [Digits, Shift+Tab and the mode cycle](../../fixtures/authorization/prompt-digits-and-mode-cycle-120x40.json) records the grant (`digit2`) but not that request's content. Ryuzi sends this message for a folder that is not yet a working directory (`directories_added` in `src/application/tools.rs`), and none for one that already is ([P20-interactive-prompts.json](../../.scratch/full-product/clearances/P20-interactive-prompts.json), `unverified.environmentUpdate`; P16-environment-context.json, `narrowed.grantUpdate`).

**A Session reopened in another directory: parity.** When a reopen's working directory differs from the one the Session's recorded environment names, Ryuzi sends the Session's first environment message unchanged. It then appends the comparator's update message, in the comparator's place and with its cache marker, and journals it. The journal gains Ryuzi record kinds for the Session's environment at creation and for each update; their format is Ryuzi's own (ADR 0010, part 4).

- The contract is print-resume's step 7 once [C06](../../.scratch/full-product/issues/06-characterize-session-lifecycle.md) records the text, its place, whether later requests and later reopens keep it, and what other changed fields add.
- Until a fixture records it, no implementation clears it ([ADR 0029](0029-clear-a-ticket-on-its-own-prerequisites.md)).

**A folder granted for the Session: parity.** After choice 2 of a permission prompt grants a folder, the next request carries, after the `tool_result`, the message `# Environment update`, ` - Additional working directories added:`, `  - {folder}`, with the comparator's cache marker. This also holds when the folder is already a working directory of the Session, the primary one included. The folder is announced, and the list of working directories gains no duplicate.

- The contract is the `digit2` case of the digits fixture once [C08](../../.scratch/full-product/issues/08-characterize-action-authorization.md) records its request content.
- A second grant of a folder that an earlier grant or `--add-dir` added stays unverified until ticket 08's queued measurement is recorded.

Rationale: the model must be told that the directory changed, and the cached prefix survives only if the first environment message stays as it was sent. P20 already sends the comparator's update text for a new folder. No accepted principle (identity, a hosted service, secrets, project-owned assets) supports a difference.

## Consequences

- [P13](../../.scratch/full-product/issues/27-recover-a-session-without-repeating-an-action.md) delivers the reopen's update and the journal's environment records. [P20](../../.scratch/full-product/issues/34-approve-or-deny-a-particular-action.md) delivers the grant's update for a folder that is already a working directory. Each waits for its C ticket's fixture, and each ticket carries an unchecked Delivery item.
- C06 and C08 each carry an unchecked Measurement item for the fixture this decision waits on.
- The sentence that the update message is "a kind Ryuzi does not send" is restated in `P20-interactive-prompts.json`, `P13-reopen-paths.json` and `P16-environment-context.json`. `directories_added` already sends it for a new folder.
- The register's print-resume and digits rows point here.
