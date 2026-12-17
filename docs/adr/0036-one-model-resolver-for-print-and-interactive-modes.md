# 0036. Resolve Models with one resolver in print and interactive modes

- Status: accepted
- Date: 2026-12-08
- Decided by: under owner delegation, as an owner ruling
- Kind: deliberate difference within the multi-provider exception of [ADR 0001](0001-parity-contract.md). The comparator has one Provider, so it has no counterpart for these rules. Where it measured a case with one Provider, Ryuzi keeps the measured behavior.
- Deviates from reference: yes: one resolver chooses among several Providers
- Spec: f04/R22; f04/R49
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Source: D33 in the wave 7 report.

ADR 0001 has `/login [provider]` add access without changing a usable Active Model, lets only an empty Session with no Active Model adopt a Provider's Default Model, and makes an ambiguous bare ID fail without dispatch. The [design](../specs/2026-12-17-product-parity/spec.md#routing-access-and-consent) requires a bare `--model` ID to match exactly one available `(Provider, Model)` pair, "even with a current Model or a Provider default", and says interactive, print and protocol callers use the same selection rules. The offline provider-routing ticket's wave 7 cycle left three points open (wave 7 report, finding 11):

- At login, its code keeps a launch-configured Model whose Provider has no access. Its clearance's wording would adopt the new Provider's Default Model instead.
- `Chat::resolve_configured` resolves a bare launch ID among Providers without access.
- Print mode resolves among Providers with access only, so it can differ from interactive mode.

In the comparator, with a configured model and no credential, the shell opens and a prompt is refused locally with `Not logged in · Please run /login` (evidence `b3e62910-7893-4e11-94e4-2ef709f620f0`).

## Decision

- **One resolver.** Print mode, interactive mode and protocol callers resolve a Model selector with the same resolver, so they never differ.
- **A bare model ID** resolves:
  1. to the active Provider (the Provider of the Active Model), if it serves the ID;
  2. otherwise to the single connected Provider (one with access) that serves it;
  3. if several connected Providers serve it, to none: the error asks for the `provider::id` form and lists the candidates' qualified IDs, changes no selection and sends nothing;
  4. if only Providers without access list it, to none: the error names those Providers and says how to connect each;
  5. if no Provider lists it, it is unknown, as before.

  A Provider serves or lists an ID through its own listing or Provider settings, never a built-in list (ADR 0001). At launch no Provider is active yet, so a bare ID that two connected Providers serve stays ambiguous.
- A qualified launch ID selects its named connected Provider directly. At login, keeping a configured Model without access requires the same named Provider for a qualified ID and a listing that includes the ID or lists no IDs. A nonempty listing that omits the ID leads to the usual default or access-only decision.
- **Where the errors appear.** In print mode the error goes to stderr before any request, and the run exits 1. In the shell, the error appears where the comparator reports a model it cannot use: the shell opens, and a submitted prompt is refused locally and sends nothing. This refusal applies while no Model is selected. The shell currently uses an already selected Default Model if initialization selected one before the launch selector failed. This edge case needs a regression check before enabling automatic defaults. The wording is Ryuzi's own and names the Providers. The measured single-Provider case keeps its measured text, `Not logged in · Please run /login`.
- **After `/login`.** These rules apply when a login gives access while the Session's Model is a launch-configured Model without access, in a Session with no history:
  - If the Provider just logged in to, now the active Provider, serves that Model, the Model stays.
  - Otherwise Ryuzi switches to that Provider's Default Model, from its own listing or Provider settings, and shows one notice naming both Model IDs, unchanged.
  - If that Provider has no Default Model, ADR 0001's rule applies: the selection does not change, and `/model` is offered.

  A usable Active Model is still kept at login, and a login with history still adds access only (ADR 0001; the design's selection table).

Rationale: a launch-configured Model without access cannot be used until a Provider that serves it is connected. After a login to a Provider that does not serve it, the user evidently means to use what they just connected, and a notice keeps the switch visible. One resolver removes the print and interactive differences the offline provider-routing ticket's reviews found. Preferring the active Provider for a bare ID follows the user's current context. Asking for the qualified form only when the choice is real keeps scripts deterministic. Naming the Providers without access tells the user how to make the ID usable.

## Options not chosen

None recorded.

## Consequences

- ADR 0001's login and ambiguity bullets read with this decision. The design's selection table and CLI resolution paragraph, and the multi-provider spec's login and `/model` bullets, state it.
- The offline provider-routing ticket's next cycle routes print mode through the shared resolver and `Chat::submit`, applies the login rule, and restates the selection states clearance of the offline provider-routing ticket and the cli resolution clearance of the offline provider-routing ticket.
- [ADR 0034](0034-apply-fallback-model-and-effort-cap-without-a-notice.md)'s `--fallback-model` and [ADR 0035](0035-log-out-of-the-active-provider-only.md)'s active Provider for `auth logout` use this resolver.

## Evidence

The fixtures and evidence ids this decision rests on are cited in Context, Decision and Consequences.
