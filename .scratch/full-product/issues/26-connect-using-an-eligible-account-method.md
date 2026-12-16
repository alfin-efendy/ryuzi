# P12: Connect using an eligible account method

ID: P12

Status: ready-for-human

Milestone: M2

Families: F04

Seams: S3, S6

Requires gates: D0, M1

Predecessors: P07

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P07: Save, reload and disconnect one Provider](21-save-reload-and-disconnect-one-provider.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Per method, complete or cancel a challenge, inspect status, expire/refresh and disconnect. Differentiate local logout from remote revocation; never advertise unsupported access as working.
- [ ] Subscription methods ([ADR 0014](../../../docs/adr/0014-providers-and-subscription-login.md)): Claude subscription OAuth, and ChatGPT/Codex subscription OAuth with Ryuzi's own sign-in and backend protocol in the executable. Claude subscription login shows the ADR's warning at login and once per Session, can turn it off in settings and never blocks; ChatGPT/Codex login shows no terms warning. Never read, copy or refresh the credentials stored by Claude Code or Codex CLI. The [Provider verification](../../provider-accounts/verification.md) records both live subscription sign-ins, listings and replies. Live refresh after expiry and remote revocation remain open. Live checks for this entry stop at "login succeeds and one prompt gets a reply" and are run by the orchestrator at the end of the parity work ([ADR 0017](../../../docs/adr/0017-live-proof-against-a-local-ollama-server.md)).
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C04](04-characterize-provider-access-and-selection.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P07](21-save-reload-and-disconnect-one-provider.md); authorized method and test account (one per subscription method).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-16, built ([ADR 0061](../../../docs/adr/0061-open-provider-access-and-model-selection-from-two-commands.md)): `/connect` and `/login` open one Provider panel (Providers with their state, methods with the subscription first and the API key last, label, masked key or browser wait); a finished sign-in is in use at once for the Session and becomes the Provider default only when there was none; with a conversation under way the history question comes first with No focused. `/setup` and `/test` are removed from the shell; `ryuzi auth setup|login|test` are unchanged.
