---
id: mods/03
type: story
title: "A mod in TypeScript loads with the files it imports"
status: ready-for-agent
blocked_by: [01]
covers: [R2]
areas: [mods/translate]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: A mod in TypeScript loads with the files it imports

## Outcome

A mod written in TypeScript or TSX runs with the files of its own plugin that it imports. Demo path: run a mod whose `register.ts` imports `./view` from `view.tsx`, and read what the imported file logged.

## Why

`code-modernization` is written in TypeScript in 27 files. Spec: mods R2, and "Resolution" in `research/runtime.md`.

## Interfaces

Consumes (exists at this ticket's base):
- the QuickJS adapter for mods, with one runtime and one thread for each mod (from 01)
- the entry of a mod that did not load: type `generic-error`, the plugin's name, the path of the mod's file, and the message `The mod did not load: <reason>. The rest of the plugin is loaded.` (from 01)
- `cargo deny`, `cargo-machete` and the notices file, which each new dependency must pass or enter (existing).
Produces (exact, because 04, 06 and 20 build on it):
- the module loader: the mod's file and every file it imports, each read, translated and checked once
- the module name `claude-code`, which a mod may import
- the globals `h` and `Fragment`, which translated JSX calls
- the syntax tree of each file of a mod

## Acceptance criteria

- [ ] AC1 Given a mod for each of the endings `.ts`, `.tsx`, `.jsx`, `.js`, `.mjs`, `.cjs`, `.mts` and `.cts`, then each loads as an ES module. Types, interfaces, enums and `import type` of a TypeScript file have no effect at run time. Verify: a test at AS5 with one plugin for each ending.
- [ ] AC2 Given `import './view.js'` where only `view.ts` or `view.tsx` exists, `import './view'`, and `import './parts'` where `parts/index.ts` exists, then each finds its file in the order of `research/runtime.md`, "Resolution". Verify: a test at the loader's interface for each row of that order.
- [ ] AC3 Given a file that two others import, and two files that import each other, then each file runs once. Verify: a test at the loader's interface.
- [ ] AC4 Given JSX in a `.tsx` or `.jsx` file, then it calls `h(tag, props, ...children)` and `Fragment`. TypeScript syntax or JSX in a `.js` file is a syntax error. Verify: a test at AS5 that logs the built value.
- [ ] AC5 Given `import type { Register } from 'claude-code'` and `import 'claude-code'`, then both load. Verify: a test at AS5.
- [ ] AC6 Given a file of 1 MiB and one byte, or files that together pass 8 MiB, then the mod does not load and the reason names the file and the limit. Verify: a test at the loader's interface at each limit and one byte above it.
- [ ] AC7 Given Oxc 0.165.1 or a later version in the manifests, then `cargo deny` and `cargo-machete` pass and the notices file names it. The pull request names the growth of the release executable. Verify: both commands, before and after, and the two file sizes.

## Test seam

AS5 of the root spec for what a mod observes. The loader's own interface (a folder goes in, modules or a reason come out) for the resolution order and the limits.

## Edge cases to pin

- A file that starts with a byte-order mark, and one with CRLF line ends.
- A line number in an error is that of the author's file, not of the translated one.
- `import.meta.url` and a top-level `await`.

## Scope

Owns: mods/translate.
Touches shared: the workspace manifest, the lockfile and the notices file (Oxc).
Out of scope: what the module `claude-code` exports (20), the wording of the other load failures (04), and a cache of translated files, which the spec leaves to the builder.

## Hints (may be stale)

- The measured set of Oxc crates is parser, semantic, transformer and codegen, 3,537,920 bytes together (`research/measurements.md`).
- `tools/ci/test/workflows.test.mjs` fails on a workspace dependency that no member takes.

## Open questions

None.
