# Pass over a refused account and remember a confirmed limit in a Combo

A Combo names an ordered set of targets, each a Provider, an account and a Model (the [provider accounts spec](../../.scratch/provider-accounts/spec.md#user-defined-combos)). Until now a Combo moved on to its next target only for a 429 or a 5xx before any content, stopped on every authentication error, and kept a limit it saw only for the running process. The comparator has one vendor and no Combo, so nothing here is copied from it. The owner decided on 2026-12-16 the five points below. This amends [ADR 0009](0009-retry-only-before-response-content.md) for an authentication failure and the journal part of [ADR 0010](0010-credentials-rejected-prompts-headless-consent-and-journal.md); the consent rule of [ADR 0001](0001-parity-contract.md) and ADR 0010 is unchanged.

**A refused account is passed over. Built.** On the first request of a Turn, before any content arrived, a refusal proven to be of the account itself moves the Combo on to its next target. The proofs are the Provider's own parsed fields or statuses, never words of a message:

- A subscription account's 401 gets exactly one refresh and one resend, before any output and unless the Turn was interrupted, in a Combo and outside one (Claude and Antigravity; the ChatGPT subscription had the same one recovery from a 401 earlier in this batch). Before this batch a Claude or Antigravity subscription 401 was final after one request. A 401 right after a refresh made for the same request is final, one refresh and one request, and a refusal of the account whatever its body says: the Claude and Antigravity paths already behaved so, and the ChatGPT subscription does since the batch's last commit. When the credential was already refreshed as it was loaded, the first 401 is the refusal.
- An API key's 401 whose error names `authentication_error`, `invalid_api_key`, `invalid_token` or `token_expired` passes over at once, without retries, or ends the Turn on the last target. A 401 without such a code is left to the retry rules of ADR 0009.
- A code of a revoked token, grant or session (`token_revoked`, `access_token_revoked`, `refresh_token_revoked`, `grant_revoked`, `session_revoked`) on a 400, 401 or 403 in the error a Claude, OpenAI or Codex adapter parses.
- In a Combo, a refresh refused with `invalid_grant`, `refresh_token_revoked` or `grant_revoked`; outside a Combo such a refresh marks the credential invalid as before.
- An Antigravity verification demand answered 403, only with the structured reason: an `error.details` entry with reason `VALIDATION_REQUIRED` of the domain `cloudcode-pa.googleapis.com`, also when it answers the project lookup. The words of the demand alone still show the notice but do not pass the Combo on.

The shell's transcript and print mode's stderr show one line, "PROVIDER account LABEL refused: REASON": the Provider's display name; the account's label, or its identifier when it has none; the reason masked, control characters replaced by spaces, cut at 512 characters. A generic 403, an account disabled for a terms violation, a temporary error, a refresh that fails for another reason and missing configuration stop the Turn as before. An explicit service restriction is never passed over ([ADR 0017](0017-live-proof-against-a-local-ollama-server.md)). A tool follow-up stays with the target that answered the Turn's first request, and the last target's refusal ends the Turn with its error.

**A confirmed limit is remembered across runs. Built.** When a Provider answers 429 with a reset or retry time, in the limit it confirms or in `Retry-After` (seconds or a date; the later of the two wins, and it must lie ahead), Ryuzi writes `combo-limits.json` in its data folder and passes that target over until the reset. One entry holds the Provider, the account identifier, the revision of the saved credential, the Model when the answer names the limit as the Model's, the time the limit was seen and the reset time. Nothing else is saved. A limit without a reset or retry time, a service restriction and a target without an account identifier or revision (the public free lane, an environment key) are not saved. A replaced account has a new revision, so an old entry does not hold it back. Bounds:

- The reset time is capped at eight days after the time seen; an entry whose reset lies further than that, or whose time seen lies in the future, is ignored.
- A file over 1 MiB, or not of the expected form, is ignored and replaced at the next write.
- At most 1,000 entries; beyond that the entries that reset latest are dropped.
- Expired and ignored entries are dropped at each write, and the file is written under a lock.

**Continuing a Turn on another account or Provider. Decided, NOT built.** A Turn may continue on another target after content or a tool round only in a Combo that carries an explicit setting of its own for it, in the shell and in print mode, with a visible notice. The same setting covers a move to another account of the same Provider and to another Provider. Signed reasoning of the old Provider is not sent to the new one. Today a failure after content, or in a tool follow-up, ends the Turn.

**Reasoning is sent only to its origin. Built.** Every reasoning block a Provider returns is stamped with its origin, the Provider and the account identifier, when the reply arrives; an environment or public key has an empty account.

- A block is sent only to its origin.
- A block without an origin, which only journals of earlier development builds hold, stays in the journal and the transcript and is never sent, counted or compacted, whatever the destination.
- A message left without any block is left out of the request.
- The journal's reasoning block gains only the optional member `origin: [PROVIDER, ACCOUNT]`; the earlier form without it is still read. The journal's record kinds are unchanged.

Fixing an origin-less block to a destination at a transfer was not kept, because a rewind, a second transfer or a failed write could separate that record from its blocks.

A running tool loop loses nothing, because its target keeps its own blocks. `/context` counts what the request would send. An Antigravity tool call's cached signature is keyed by account, revision and Model.

**The consent rule is unchanged.** A Session with history goes only where its history already went, unless the user consented. In such a Session a refused account is passed over only to targets the history may go to: the targets of the same Provider and account as the Turn's first target, which needs consent itself when it differs from where the history went; passing over a target never makes a later target allowed. A headless run still refuses a transfer (ADR 0010).

**Print mode with a Combo** reads the saved accounts' quota and the remembered limits from the protected store, and connects no default account the Combo does not name.

Evidence: static reading and offline tests of the code (`src/application/chat.rs`, `src/application/chat/routing.rs`, `src/domain/journal.rs`, `src/adapters/output/credentials.rs`, `src/adapters/output/quota.rs`, `src/adapters/input/print.rs`, `tests/provider_accounts.rs`); no Provider was asked live, and the comparator has nothing to measure.

Consequences and open points:

- The third point waits for its build; until then a refusal or limit after content stops the Turn.
- A remembered limit is trusted until its reset time even if the Provider lifts it earlier.
- In print mode a refusal line does not count as started output, so `--fallback-model` still applies to the Turn (static reading and an offline test, not measured).
