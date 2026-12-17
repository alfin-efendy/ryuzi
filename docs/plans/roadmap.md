# Ryuzi roadmap: its own hosts after the terminal

Recorded 2026-12-16 as an owner ruling. This file names direction, not design: nothing here is specified, scheduled or cleared for work. Each host gets its own design and decision records before any ticket is cut.

## The direction

The first release is the terminal program on Windows. After it, Ryuzi grows its own hosts, so that every feature that depends on a host works inside Ryuzi's own ecosystem and not on the hosted services of the comparator's vendor:

| Host | What it is | Slices it lets Ryuzi deliver |
| --- | --- | --- |
| A web app for self-hosting | A server the user runs themselves, with a browser client | [P41](../../.scratch/full-product/issues/55-continue-a-remotely-owned-session.md) (continue a remotely owned Session), [P43](../../.scratch/full-product/issues/57-request-a-hosted-review-gateway-or-sharing-operation.md) (review, gateway, sharing), the browser part of [P40](../../.scratch/full-product/issues/54-use-an-optional-browser-mobile-or-voice-capability.md) |
| A desktop app | A windowed host on the user's machine | the desktop part of [P38](../../.scratch/full-product/issues/52-hand-a-session-to-an-editor-or-desktop-host.md) (hand a Session to a host) |
| An editor (IDE) extension | A host inside the user's editor | the editor part of [P38](../../.scratch/full-product/issues/52-hand-a-session-to-an-editor-or-desktop-host.md) |
| A mobile app | A client on the user's phone | the mobile and voice parts of [P40](../../.scratch/full-product/issues/54-use-an-optional-browser-mobile-or-voice-capability.md), following a Session from [P41](../../.scratch/full-product/issues/55-continue-a-remotely-owned-session.md) |

The mapping of slices to hosts is a first reading of the tickets, not a ruling; the design of each host settles it. The characterization tracks [C13](../../.scratch/full-product/issues/13-characterize-host-handoff.md) and [C14](../../.scratch/full-product/issues/14-characterize-hosted-capabilities.md) measure what the comparator does at these seams and stay open for that purpose.

## What this changes now

- The slices above are **deferred to the roadmap**, not dropped: the ruling of the same date that left P40 and P43 out of the first release and deferred P38 and P41 stands for the first release only.
- The terminal program keeps the seams a later host attaches to: one owner per Session with detach and reattach ([P36](../../.scratch/full-product/issues/50-detach-and-reattach-to-one-owner.md)), the structured protocol for programmatic clients, and Provider access that does not assume a terminal. No host-specific code is written before a host's design exists.

## Open

- The order of the four hosts, and which comes first.
- Where organizational policy of [P42](../../.scratch/full-product/issues/56-inspect-account-quota-and-organizational-policy.md) belongs once a self-hosted server exists.
- Further platforms for the terminal program ([P49](../../.scratch/full-product/issues/63-certify-an-additional-claimed-platform.md)) relative to the hosts.
