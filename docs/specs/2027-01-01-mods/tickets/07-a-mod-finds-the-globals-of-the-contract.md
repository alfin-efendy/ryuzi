---
id: mods/07
type: story
title: "A mod finds the globals of the contract and no others"
status: ready-for-agent
blocked_by: [02]
covers: [R16]
areas: [mods/globals]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: A mod finds the globals of the contract and no others

## Outcome

A mod uses `URL`, `TextEncoder`, `crypto`, `structuredClone`, `console` and the other globals of the contract as it does in Claude Code. What a mod must not have is not there. Demo path: run a mod that logs `(1234567).toLocaleString('en-US')` and `typeof fetch`, and read `1,234,567` and `undefined`.

## Why

QuickJS has the language and nothing around it, and both published mods call some of these globals. Spec: mods R16, and "Globals" in `research/runtime.md`.

## Interfaces

Consumes (exists at this ticket's base):
- the QuickJS adapter for mods, with one runtime and one thread for each mod (from 01)
- the table of names, with its blocks of lines (from 02)
Produces (exact, because 09 and 16 build on it):
- the globals `AbortController` and `AbortSignal` with `abort`, `timeout` and `any`
- the other globals of the contract, without the four timers

## Acceptance criteria

- [ ] AC1 Given a mod, then `AbortController`, `AbortSignal`, `TextEncoder`, `TextDecoder`, `URL`, `URLSearchParams`, `atob`, `btoa`, `structuredClone`, `crypto.subtle.digest`, `crypto.randomUUID`, `crypto.getRandomValues` and `performance.now` answer as the contract says. Verify: a test at AS5 for each, with the values of the standard's own examples.
- [ ] AC2 Given `structuredClone` of plain data, a Date, a RegExp, a Map, a Set, a buffer and an Error, then each copy is equal and apart. Given a function, then it throws. Verify: a test at AS5.
- [ ] AC3 Given `console.log`, `info`, `warn`, `error` and `debug`, then each writes its values to the debug log with the plugin's name, and nothing to stdout or the screen. Verify: a test at AS5 with a debug log.
- [ ] AC4 Given `eval('1')`, `Function('return 1')` and `new Function('return 1')`, then each throws. `typeof` gives `undefined` for `fetch`, `process`, `require`, `Intl` and `WebAssembly`. Verify: a test at AS5.
- [ ] AC5 Given the numbers and dates of a fixture that holds the reference's answers, then `toLocaleString('en-US')` and `toLocaleString()` of a number, and `toLocaleString`, `toLocaleDateString` and `toLocaleTimeString` of a date for `en-US`, give the same texts. Verify: the fixture, recorded in the reference build, and a test that compares it.
- [ ] AC6 Given a mod that changes `Array.prototype.map`, then another mod and Ryuzi's own code for mods are not affected. Verify: a test at AS5 with two mods.

## Test seam

AS5 of the root spec, with mods that log what they find. The fixture of AC5 is recorded with the capture tools of the repository.

## Edge cases to pin

- `new URL('./a', 'file:///C:/x/b')` and a URL with a wrong port.
- `atob` of text that is not base64 throws an error with a name that a mod can read.
- `toLocaleString` with another language than `en-US` gives the `en-US` text and does not throw.
- Negative numbers, `NaN`, and numbers with more than three decimals.

## Scope

Owns: mods/globals.
Touches shared: the table of names and the coverage list (its own blocks).
Out of scope: `setTimeout`, `setInterval` and their ends (16), and the module `claude-code` (20).

## Open questions

None.
