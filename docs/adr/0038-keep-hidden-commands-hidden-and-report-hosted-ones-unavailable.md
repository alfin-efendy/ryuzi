# 0038. Keep hidden commands hidden, report hosted-service commands unavailable, and list /color's choices

- Status: accepted
- Date: 2026-12-08
- Decided by: under owner delegation, as an owner ruling
- Kind: parity with identity substitution for the menu and the `/color` list. Running a command that serves the comparator's vendor-hosted service is a deliberate difference, as in [ADR 0022](0022-substitute-hosted-service-spans-in-hidden-option-messages.md).
- Deviates from reference: yes: a command that serves the vendor-hosted service reports itself unavailable
- Spec: f03/R9; f08/R46; f04/R43; f04/R44; f10/R41; f11/R59; f14/R33; f14/R34; f14/R35; f14/R36; f14/R37; f14/R39
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Source: D35 in the wave 7 report.

The command-and-mention discovery ticket's wave 7 cycle left three proposals to the owner:

- **Hidden built-ins.** The comparator lists some commands only when the query is exactly their name, in any case: `/agents`, shown as `/agents (removed)`, whose Enter says the wizard has been removed, and `/heapdump`, `/pro-trial-expired`, `/workflow-launch-exec`, `/__remote-workflow` and `/sandbox` (evidence `72a1d676-6f4f-438c-959e-441df441dbe5`, case hidden120, outside the fixtures). Other hidden names are never listed. In [unavailable commands](../../tests/fixtures/discovery/unavailable-commands.json) (evidence `aa66389b-d319-46f2-8880-15f9b9d5e7a1`), `/upgrade` shows `No commands match "/upgrade"` and, typed in full, is refused with `/upgrade needs a {assistantName} subscription. This session uses ANTHROPIC_API_KEY instead.` `/extra-usage` gives `Unknown command: /extra-usage`. The command-and-mention discovery ticket shows `No commands match` for all of them and reports `/upgrade` and `/extra-usage` as unknown.
- **Hosted-service wording.** `/login` and `/logout` name an Anthropic account, `/feedback` sends to the vendor, `/mobile` shows the vendor's mobile app and `/radio` plays the vendor's radio. The command-and-mention discovery ticket lists them as recorded and does not claim them.
- **The `/color` list.** [Commands with arguments](../../tests/fixtures/discovery/argument-commands.json) (evidence `86f802c9-9a81-417e-9660-0d78558dba2a`) records it. Tab on `/col` lists the nine choices `red`, `blue`, `green`, `yellow`, `purple`, `orange`, `pink`, `cyan` and `default` in the menu rows, with nothing selected. Down walks them and wraps after ten presses, Up wraps to `default`, and Tab inserts a choice without a space. `/color mauve` is refused with the list. The command-and-mention discovery ticket shows only the `[red|blue|…]` hint: the filter and aliases clearance of the command-and-mention discovery ticket narrows the list out as session state (M3) and queues it for the command-discovery characterization.

## Decision

- **Hidden built-ins: parity.** Ryuzi keeps the comparator's hidden built-in commands hidden exactly as the comparator does. The six names above are listed only on an exact query in any case, with the comparator's rows and identity spans substituted. Names the comparator never lists, such as `/upgrade`, are never listed. A name it treats as unknown, such as `/extra-usage`, stays unknown.
- **Commands that serve a hosted service.** A hidden built-in that serves the vendor's hosted service follows ADR 0022's not-available message. When run, it shows one result row, `/<name> is not available in Ryuzi.`, and sends no request. `/upgrade` shows that row in place of its subscription refusal. Owner edit, 2026-12-09 (D37): typed with arguments, `/upgrade` then shows the comparator's own `∷ Args from /upgrade: <args>` row after that line (parity). The one result row replaces the row that names the hosted service; the arguments row names none. The command-and-mention discovery ticket's next cycle classifies the six exact-name commands from the command-discovery characterization's measurement of what each does on Enter.
- **Hosted-service wording** follows ADR 0003's span-by-span substitution and ADR 0022. Rows and results that name the comparator's product, vendor or hosted service get neutral or Ryuzi wording. A visible command that only serves the vendor's hosted service, such as `/feedback`, `/mobile` and `/radio`, stays listed and, when run, gives ADR 0022's line above. `/login` and `/logout` describe Ryuzi's own Provider login ([ADR 0014](0014-providers-and-subscription-login.md), [ADR 0035](0035-log-out-of-the-active-provider-only.md)).
- **`/color`: parity.** The choice list is the comparator's, as the fixture shows it. The command-and-mention discovery ticket's narrowing is reverted, because no fixture supports it. Only applying the color is session state.

Rationale: hidden names are part of the comparator's observable menu, and listing them on an exact name keeps its ranking and no-match rows the same. A command whose only function is the vendor's hosted service cannot work in Ryuzi without acting as another client (ADR 0017), and one clear line says so, as ADR 0022 does for options. The `/color` list is characterized, so a narrower list would be a mismatch with no recorded reason.

## Options not chosen

None recorded.

## Consequences

- The command-and-mention discovery ticket's next cycle implements the hidden built-ins, the hosted-service rows and results, and the `/color` list. Its parity run compares them with `72a1d676-…`, `aa66389b-…` and `86f802c9-…`.
- The command-discovery characterization's queued item for the hidden built-ins' rows no longer depends on this decision. The command-discovery characterization measures their rows and their Enter.
- The register's rows for commands with arguments and unavailable commands point here.
- Owner edit, 2026-12-09, under delegation: D37 in the wave 8 report (finding 6) settles how "one result row" reads for `/upgrade` with arguments. The comparator draws `∷ Args from /upgrade: <args>` under its subscription refusal, with the arguments as typed, such as `now` and `a  b` (the command-and-mention discovery ticket's differential pairs spaces120 and spaces2120, evidence `996e850c-0765-4c3c-8962-b4d724b85e8f` and `7529eb10-e9c5-4154-b006-5251d9e0d179`). Ryuzi draws the same row after `/upgrade is not available in Ryuzi.`. This is parity: the row is the comparator's own and names no hosted service, as ADR 0022 keeps messages that do not depend on the service. Which arguments get the row, such as secret-like ones or those of a command marked sensitive, stays with the command-discovery characterization's queued measurement.
- Owner edit, 2026-12-12, under delegation: D57 in the delivery map's open decisions (the command-and-mention discovery ticket's Decide item of 2026-12-09) settles the names that are off for this set-up. Kind: deliberate difference for the reason row (this ADR, [ADR 0022](0022-substitute-hosted-service-spans-in-hidden-option-messages.md)); parity for visibility, the arguments row and history.
  - Every name in the comparator's off-for-setup table except `/logout` is a hidden built-in that serves the vendor's hosted service, under the rule above. These are the 27 names refused in launches 2 to 5 of [the `Args from` row under refusals](../../tests/fixtures/discovery/slash-args-row-120x40.json) (evidence `21896b3a-2dcf-431a-bb65-71238cf83f11`), `/upgrade` included: `/advisor`, `/artifact-capabilities`, `/artifact-diagramming`, `/artifacts`, `/autofix-pr`, `/chrome`, `/claude-in-chrome`, `/design`, `/design-login`, `/design-sync`, `/desktop`, `/import`, `/install-github-app`, `/install-slack-app`, `/privacy-settings`, `/rate-limit-options`, `/remote-control`, `/remote-env`, `/schedule`, `/skill-doctor`, `/slides`, `/teleport`, `/ultrareview`, `/upgrade`, `/usage-credits`, `/voice` and `/web-setup`.
  - Such a name is never listed. Typed in full, it shows `/<name> is not available in Ryuzi.` in place of the comparator's reason. When arguments were typed, the comparator's own `Args from /<typed>: <args>` row follows, with secret-like text masked. No request is sent.
  - A name leaves this list only when a Ryuzi ticket delivers a working local counterpart, under that ticket's own ruling.
  - Amended 2027-01-01: `/skill-doctor` leaves this list when f10-extensions-and-hooks/24 delivers it. The command reads only the Sessions on this machine and serves no hosted service.
  - Amended 2027-01-01: `/sandbox` keeps its hidden row and is answered like these names. Ryuzi has no sandbox for commands before the first release (product-parity/D52). When `/sandbox` is run, with or without arguments, it shows `/sandbox is not available in Ryuzi.` in place of the comparator's sentence about macOS, Linux and WSL2, because Ryuzi has no sandbox there either. Kind: deliberate difference, until the sandbox is built.
  - Rationale: the comparator's three reasons name a subscription, a traffic switch and a base URL of the vendor's service, none of which Ryuzi has. `main` already behaves this way (the command-and-mention discovery ticket's parity check `b4a2c6f9-dcff-4851-9170-1804830eb01b`). This confirms the 26 names besides `/upgrade` that the command-and-mention discovery ticket lists as unverified in the args row under refusals clearance of the command-and-mention discovery ticket.

## Evidence

The fixtures and evidence ids this decision rests on are cited in Context, Decision and Consequences.
