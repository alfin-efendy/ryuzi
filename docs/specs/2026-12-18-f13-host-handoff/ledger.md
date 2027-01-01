# Ledger: F13 Host handoff

Requirements: [spec.md](spec.md). Rules: product-parity R8 and R14.

Each open row names the work ticket that closes it, from [the ticket set](tickets/00-epic.md). The deferred rows R4 and R8 to R17 have no ledger row; ticket 08 of the set holds them.

| Requirement | State | Proof or gap | Ticket |
|---|---|---|---|
| R1 | unmeasured | gap: nothing records the reference's `/copy` and `/copy N` messages on the screen; Ryuzi lists `/copy` in its catalog and does nothing on Enter | f13-host-handoff/03 |
| R2 | unmeasured | gap: nothing records the picker of code blocks and quotes, or `copyFullResponse`; Ryuzi has neither | f13-host-handoff/04 |
| R3 | unmeasured | gap: nothing records the order of the copy paths, the OSC 52 bytes, the temporary file or the notices; Ryuzi writes only the Windows clipboard, from the export dialog and the sign-in screen | f13-host-handoff/02 |
| R5 | unmeasured | gap: nothing records the protocol registration on Windows or its retry marker; Ryuzi registers no handler and has no `disableDeepLinkRegistration` | f13-host-handoff/05 |
| R6 | unmeasured | gap: nothing records a deep link launch, its Windows terminal choice or its errors; Ryuzi has no `--handle-uri` | f13-host-handoff/06 |
| R7 | unmeasured | gap: nothing records what the four deep link launch options change in the launched Session; Ryuzi lists them as hidden options without an effect | f13-host-handoff/07 |
| R18 | unmeasured | gap: nothing records an `install-plugin` link or its errors, and Ryuzi has no `--handle-uri` | f13-host-handoff/09 |
| R19 | unmeasured | gap: nothing records when the reference writes `githubRepoPaths`, and Ryuzi never writes it | f13-host-handoff/10 |
