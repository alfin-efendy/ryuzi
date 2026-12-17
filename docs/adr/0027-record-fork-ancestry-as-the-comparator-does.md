# 0027. Record a fork's ancestry as the comparator does, and keep /clear and /export records out of history

- Status: accepted
- Date: 2026-12-07
- Decided by: under owner delegation, as an owner ruling
- Kind: parity of the ancestry format, in Ryuzi's own session store. Deliberate difference for the `/clear` and `/export` records.
- Deviates from reference: yes: the records of /clear and /export stay out of history
- Spec: f06/R18; f06/R19; f06/R23
- Amends: 0010
- Amended by: none
- Superseded by: none

## Context

Source: D25 in the wave 5 report. It extends [ADR 0013](0013-command-records-are-not-turns.md) and narrows [ADR 0010](0010-credentials-rejected-prompts-headless-consent-and-journal.md)'s journal part for fork ancestry.

ADR 0010 gives Ryuzi its own journal and does not mirror the comparator's private format. ADR 0013 covers only `/login` and `/model`. The session-lifecycle characterization's wave 5 fixtures are on `c06/w5-c06-session-create-continue-fork` (`cc5f0e3`) and not yet on `main`. Wave 6 fixes the wording of two of them, the resume picker's `{size}` form and the `/export` result's wrap in `clear-and-export-120x40.json`; the measurements stand. They record:

- **A print fork** (`print-fork.json`, evidence `bc29ac80-c9e5-4bfc-b106-e9c6a72894eb`). `--fork-session` with `--resume <id>` or `-c` writes a new session ID and file. The file holds a copy of each parent record that has a `uuid`, with the same `uuid`, `parentUuid`, timestamp and content. Only `sessionId` changes, and copied user records take the forking invocation's `promptId`. Each copied assistant record gains `requestSessionId`, the parent's ID. That field is the only trace of ancestry: the fork's own records name no parent, and the parent file stays unchanged byte for byte. In a fork of a fork, the first turn's assistant keeps `requestSessionId` naming the first session, and the later copied assistants name the intermediate one.
- **`/clear` and `/export`** (`clear-and-export-120x40.json`, evidence `21d76a21-8107-424e-975e-250d78b5b560`). Each `/export <file>` adds a caveat, the command and its output, with the absolute path, as user records in the session. `/clear` starts a new session ID and file and keeps the old file. The new session's first request holds the `/clear` caveat, command and empty output, and nothing of the old session. Whether a later request in the same session carries the `/export` records was not observed, because `/clear` came between them.

## Decision

**Ancestry: parity of format, Ryuzi's paths.** A Ryuzi fork records its parent exactly as the comparator does. It copies the parent's records with the comparator's fields and values. Each copied assistant record carries `requestSessionId`, naming the Session whose request produced it, and keeps that value through later forks. No other field names the parent, and the parent's records are not changed. The records live in Ryuzi's own session store under [ADR 0004](0004-own-profile-and-environment-namespace.md). ADR 0010's journal rules (the exclusive writer, per-record checksums, unknown outcomes) still apply to every record.

**`/clear` and `/export`: deliberate difference.** Their records are command records under ADR 0013. They appear in the transcript, are stored as non-turn events, and are never sent to the Provider. Where the comparator sends the `/clear` records in the new session's first request, Ryuzi sends only the new prompt and its context.

Rationale: a fork's records are what resume, export and later tools read, so a format that matches the comparator's keeps the ancestry legible the same way. Ryuzi's own store keeps the comparator's private files out of reach (ADR 0001). Clearing and exporting act on the Session; they are not part of the conversation the user holds with the model ([glossary](../../GLOSSARY.md)).

## Options not chosen

None recorded.

## Consequences

- ADR 0010's "the comparator's private format is not mirrored" no longer covers the copied records of a fork and their `requestSessionId`. It still covers the journal's storage, fencing and checksums.
- A request after `/clear` differs from the comparator's by the absence of the `/clear` records. A request in a Session that ran `/export` carries no export records.
- Interactive forks, a fork of a session made in another workspace, and `/export` without an argument are unmeasured. They need fixtures before an implementation clears them.
- The tickets from the Session-recovery ticket to the fork, clear and export ticket follow this decision. They clear against the session-lifecycle characterization's fixtures once those are integrated, and links to the fixtures are added then.

## Evidence

The fixtures and evidence ids this decision rests on are cited in Context, Decision and Consequences.
