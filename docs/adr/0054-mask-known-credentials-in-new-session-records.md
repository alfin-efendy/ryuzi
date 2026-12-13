# Mask known credentials in new Session records

Accepted by the owner on 2026-12-13 for P15. This amends the [journal contract](0010-credentials-rejected-prompts-headless-consent-and-journal.md) for newly recorded text. It also applies when a shell or print launch adds a Turn to a reopened Session.

An opaque credential echoed in a reply could be recognized when exporting the live Session and missed on a later launch after the account changed. A new process cannot identify an arbitrary old credential by its shape. Storing the credential or a persistent fingerprint for future exports would add sensitive state to the Session.

Ryuzi keeps a process-local mask for connected API keys, access tokens and refresh tokens, including Combo accounts. The public access sentinel is excluded. Before appending a new record, replace known credentials in textual content with `<token>`. Omit a signed thinking block if it would require editing. Keep the original live request and reply, identifiers and ancestry. A later launch or fork uses the saved text, so the Model sees the replacement on resume. The mask also applies to the live export and its suggested name after an account change or logout.

Do not rewrite earlier journal entries. Existing exports, old records containing credentials no longer known, arbitrary unrelated secrets and binary attachments are outside this decision. The [print check](../../tests/sessions.rs) compares the live request, journal prefix and resumed history. The [shell check](../../tests/terminal_sessions.rs) changes the credential and endpoint, confirms the transfer, exports, and checks the next request on a loopback receiver.
