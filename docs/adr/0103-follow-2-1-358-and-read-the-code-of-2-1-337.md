# 0103. Follow the reference at 2.1.358, and read the code of 2.1.337

- Status: accepted
- Date: 2027-01-01
- Decided by: the owner for the version; the rest is the agent's call
- Kind: process. It decides which version of the reference the parity decision means, so it is neither parity nor a deliberate difference.
- Deviates from reference: no
- Spec: product-parity/D50
- Amends: 0078 (the version only)
- Amended by: none
- Superseded by: none

## Context

Every spec, fixture and ticket of Ryuzi was written against Claude Code 2.1.337. On 2027-01-01 the owner asked for the newer version, 2.1.358, as the reference.

The two versions cannot be read in the same way:

- The modules of 2.1.337 can be extracted from its executable and searched. The specs quote them.
- The executable of 2.1.358 is compiled ahead of time, and its modules are empty. What can be read is the vendor's changelog, the strings of the executable (among them the prompt texts and the names of settings and variables), and the tool types in `sdk-tools.d.ts` of its package.

The changelog from 2.1.339 to 2.1.358 holds 1186 entries that say what changed. Of these, 931 concern the terminal program. Read against the specs, 396 of the 931 have no effect on Ryuzi, 187 fix a fault that Ryuzi has to be checked for, and the others add a requirement or change one, an open ticket or a delivered behaviour.

The measuring harness runs both versions. It starts the executable offline against the mock Provider and needs none of its code.

## Decision

- **The reference is Claude Code 2.1.358.** The parity decision ([ADR 0001](0001-parity-contract.md)) means this version.
- **What the changelog does not touch counts as unchanged.** The modules of 2.1.337 stay the source for reading, and a recording of 2.1.337 stays valid proof.
- **What an entry touches is measured on 2.1.358** before Ryuzi builds it or changes it. Until then the ledger row says so in its gap.
- **A fault is not copied** when the changelog says that the vendor fixed it, also where a recording of 2.1.337 shows it. The ticket cites the entry.
- **A name that 2.1.337 has and the strings of 2.1.358 lack** is checked with a run of 2.1.358. When it is gone, its requirement is withdrawn.
- **A recording made from now on uses 2.1.358.** Where a spec or a ticket says "the pinned reference build", it means the version this record names. A fixture names the version it was recorded from.
- **The version moves again only by a decision of the owner**, in a record that amends this one. Ryuzi does not follow each release of the vendor.

The harness starts private copies of the two executables, because an installed one updates itself. Their SHA-256 values are `3aa9da6362ba934b2fd096415918aab8281aa8c9d0fd03341477de9fbfaf5454` for 2.1.358 and `22c67de30d21ccd540329b9c81d045f023338be79ebfbce700be8656bae44a9a` for 2.1.337. The older one is still run to compare the two versions.

[ADR 0078](0078-measure-managed-settings-in-a-disposable-container.md) keeps its method. Its container runs the Linux build of 2.1.358.

## Options not chosen

- Stay on 2.1.337: every ticket could still be read from the code, but Ryuzi would be built to a version that its users no longer run, with faults the vendor has fixed.
- Measure everything again on 2.1.358: more than half of the entries touch nothing that Ryuzi has measured or built, so most recordings would come out the same.
- Follow the newest version at all times: the target would move while a ticket is being built, and no recording would stay valid.

## Consequences

- The family specs keep the words "the reference build 2.1.337" in their summaries, and their quotes name its modules. Both stay true: they say where the quote was read.
- A change that the changelog does not mention is not noticed until a run of 2.1.358 shows it. The versions 2.1.338 and 2.1.342 to 2.1.344 have no section in it, and the sections of 2.1.350, 2.1.351 and 2.1.355 to 2.1.357 say only "Bug fixes and reliability improvements".
- A requirement taken from the changelog cites it in the form that the root spec gives.
- Some entries change what Ryuzi has delivered. Each gets a ticket, and the behaviour stays as it is until that ticket lands.
- D50 of the [root spec](../specs/2026-12-17-product-parity/spec.md) records this decision.

## Evidence

- The harness's smoke check on 2.1.358, 2027-01-01: `pin 3aa9da6362ba934b`, exit 0, one request, no process left and no connection outside the loopback. Its interactive example `s3-escape` ran with no failed step.
- The reading of the changelog against the specs and the ledgers, 2027-01-01.
- The owner's request and his yes to the version, 2027-01-01.
