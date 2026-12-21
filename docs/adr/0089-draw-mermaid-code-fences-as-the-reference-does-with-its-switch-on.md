# 0089. Draw mermaid code fences as the reference does with its switch on

- Status: accepted
- Date: 2026-12-21
- Decided by: the orchestrator under the owner's delegation, on the owner's request of 2026-12-21 (from his own run of the shell: "mermaid diagram belum ter render", "mermaid diagrams are not drawn yet")
- Kind: parity, which of two recorded states of the reference a new Session follows
- Deviates from reference: yes: for a supported mermaid code fence a new Ryuzi Session draws the diagram where a fresh profile of the reference shows the source
- Spec: f02-terminal-interaction/R82
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Build 2.1.337 carries a built-in terminal plugin that draws the mermaid code fences of a reply in place as box-drawing text. It draws flowcharts and sequence diagrams. The plugin is available only while a remote switch (`tengu_mermaid_mod`) answers true. The default in the source is false, a fresh profile draws nothing, and no command, setting, variable or installation turns the drawing on. In screen-reader mode the reference never draws.

[Spike 88](../specs/2026-12-18-f02-terminal-interaction/tickets/88-mermaid-fences.md) traced this and recorded both states through the stock harness, the enabled one from a profile seeded with the switch's value: [Mermaid fences](../specs/2026-12-18-f02-terminal-interaction/research/mermaid-fences.md), sections 1, 2 and 7. How often the switch is on for the reference's users is not known and cannot be measured from here.

The owner ran Ryuzi's shell on 2026-12-21 and reported that mermaid diagrams are not drawn. Ryuzi has no remote switches.

## Decision

Ryuzi draws a supported mermaid code fence of a reply wherever the reference draws it with its switch on:

- In the fullscreen and the classic renderer, the cells of the `seed-*` cases are Ryuzi's expected output.
- Screen-reader mode keeps the source, as both reader arms of the recording do.
- A fence the enabled reference keeps as source stays source: an unsupported kind, malformed or unfinished source, a source or a drawing over a limit, and a drawing that does not fit the width.
- The next Turn sends the reply as the Model wrote it. The drawing is presentation only.
- No command, setting, variable or remote switch controls it.

Rationale: the owner asked for the drawing. The enabled behaviour is recorded and a script reaches it, so it is a capability of the reference, and product-parity/D23 and D46 do not withdraw it. A local switch would be a control the reference does not have, which the owner's rule for this rewrite excludes. Never drawing would leave out an observable capability.

## Options not chosen

- **A local opt-in, off by default** (a setting or a variable named under [ADR 0004](0004-own-profile-and-environment-namespace.md)). It reproduces both recorded states, but it adds a control with no counterpart in the reference, and the owner would have to turn on what he asked for.
- **Never draw.** This matches a fresh profile and gives up a capability the reference has.
- **A remote switch of Ryuzi's own.** Ryuzi has no service that could answer one.

## Consequences

- For a drawable fence a new Ryuzi Session differs from a fresh profile of the reference. Both states stay in the recording: tests compare Ryuzi with `seed-*` and with both reader arms, and `default-*` stays as the evidence of the difference.
- R82 is `in; Deviates: ADR 0089`. R83 to R86 describe the enabled behaviour itself and deviate from nothing.
- The recording was taken on the inbox console host ([ADR 0001](0001-parity-contract.md), [ADR 0083](0083-keep-ryuzis-terminal-test-harness.md)). Streaming redraws, a resize while a drawing is shown and Windows Terminal are not measured.
- Ryuzi ships none of the reference's module. The drawing is Ryuzi's own code in the terminal adapter, built by the tickets 89 to 96 of f02-terminal-interaction.

## Evidence

- [Mermaid fences](../specs/2026-12-18-f02-terminal-interaction/research/mermaid-fences.md): sections 1 (what was recorded), 2 (what turns the drawing on) and 7 (the three possible rulings).
- [The recording](../../tests/fixtures/terminal/mermaid-fences-120x40.json): evidence `2c7566cc-b394-4b4e-9384-e0fe96ae791c`, the cases `default-*` and `seed-*` with their reader arms.
