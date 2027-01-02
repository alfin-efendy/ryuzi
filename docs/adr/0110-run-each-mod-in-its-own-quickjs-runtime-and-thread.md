# 0110. Run each mod in its own QuickJS runtime and thread

- Status: accepted
- Date: 2027-01-02
- Decided by: the owner for QuickJS in place of V8 and for one runtime each; the bounds are the agent's call, approved with the spec by the owner
- Kind: architecture, script execution
- Deviates from reference: yes: the reference runs all mods in one worker and sets no bound on their memory
- Spec: [mods](../specs/2027-01-01-mods/spec.md), D7, D8, D17 and D18
- Amends: none
- Amended by: none
- Superseded by: none

## Context

A mod is a plugin's JavaScript or TypeScript that runs inside the program for as long as the Session does. Mods written for Claude Code must run unchanged. Ryuzi already carries QuickJS for highlight.js (ADR 0085) and for workflow scripts (ADR 0088). A workflow's runtime ends with its script and loads no modules, so a mod cannot use it.

The owner wants the program light. On 2027-01-01 its release executable for Windows had 42,522,624 bytes.

## Decision

Each mod runs in a QuickJS runtime of its own, on a thread of its own, behind a port of the engine. Oxc translates TypeScript and JSX. The adapter shares no runtime with the one for workflows, and no file outside an output adapter names the engine (ADR 0074).

Ryuzi switches a mod off for the rest of the Session when it runs 5 seconds without giving way or holds more than 128 MiB. The other mods and the screen go on. A Session without a mod starts no runtime and no thread for mods.

## Options not chosen

- **V8 in the executable.** It drew the live map of `claude-security` 1.9 to 3.8 times as fast and brings `Intl`. It adds 44.7 MB to the executable, and it ended the whole process in three of nine tries to use up its memory.
- **V8 in a helper process.** A mod could then not end Ryuzi, but the size stays, and a second process and a protocol come with it.
- **One QuickJS thread for all mods**, as the reference has one worker. An endless loop in one mod would stop them all.

## Consequences

- Oxc and the layout library taffy are new dependencies. Together they added 3.7 MB in a measurement outside Ryuzi, and the spec allows 5 MB.
- QuickJS has no `Intl` and no JIT. Ryuzi supplies `toLocaleString` for `en-US`, and a hook gets the longer time limits that the reference has for a build without a JIT.
- Mods cannot see each other's variables. Each one costs a thread, which sleeps while the mod has nothing to do.
- A mod that needs WebAssembly does not run. The third spec of mods decides about it.

## Evidence

- [Measurements of 2027-01-01](../specs/2027-01-01-mods/research/measurements.md): small programs on one Windows PC, not Ryuzi itself.
- [The engine of a mod in the reference](../specs/2027-01-01-mods/research/runtime.md).
- The owner's answers, 2027-01-01 and 2027-01-02.
