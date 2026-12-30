# 0063. Open a Session and drive a Turn in one engine

- Status: accepted
- Date: 2026-12-17
- Decided by: the owner's ruling (the folders `apps/cli` and `crates/ryuzi-engine`) and the owner's delegation (the rest)
- Kind: process (agent's call)
- Deviates from reference: no
- Spec: none
- Amends: none
- Amended by: none
- Superseded by: none

## Context

The folders `apps/cli` and `crates/ryuzi-engine` are the owner's ruling of that day. The rest was decided under the owner's delegation and follows the owner's ruling that Ryuzi stays a one-to-one rewrite.

Print mode assembles a Session in `apps/cli/src/main.rs` and `apps/cli/src/adapters/input/print.rs` and drives each Turn in `print.rs`. The shell has its own paths in `apps/cli/src/adapters/input/tui/shell.rs` (its Shell implementation), `apps/cli/src/adapters/input/tui/building.rs` (its Session building) and `apps/cli/src/adapters/input/tui/conversation.rs`. They share the tool loop in `crates/ryuzi-engine/src/application/tools/turn_loop.rs`, but each change common to both drivers has to be written and reviewed twice.

The two paths have already drifted. Print mode supplies a PreToolUse hook to `run_with_hooks`. The shell calls `run_turn`, which supplies no tool hooks. Print mode enables agents and sends an isolated request on their behalf. The shell's `start` marks the same request unreachable.

## Decision

**One engine.** The engine alone assembles a Session from settings, permission policy, tools, tool servers, hooks, Provider access and the journal. The shell's Turn thread moves into the engine. It sends the request, runs the tool rounds, asks permission, runs hooks and ends the Turn. Print mode becomes the second client of the same Turn driver.

**What a client can answer.** A client declares separately whether it can answer a permission question, put a question to the user, ask for plan approval or take a sign-in step. This replaces the single interactive flag. The engine asks only for answers the client declared. Otherwise it takes the recorded non-interactive outcome for that request. For example, print mode leaves a permission question unanswered and never offers the tool that asks the user a question.

**One owner thread per Session.** The engine runs synchronously, without an asynchronous runtime. Calls block. Channels carry events to the client and answers back. A Session does one thing at a time by design. The code is already synchronous and that keeps the tests deterministic. Several Sessions in one process will each have their own thread.

**Two crates.** The terminal program in `apps/cli` calls the engine library in `crates/ryuzi-engine` directly. The server and protocol get their own crates when we build a second kind of client.

A desktop, web or server client will use the comparator's own `stream-json` control messages over standard input and output for permission requests, mode changes and interrupts. Ryuzi defines no wire protocol of its own. The aim is a one-to-one rewrite of the comparator with one intended difference, access through any Provider ([ADR 0001](0001-parity-contract.md)).

## Options not chosen

**Alternatives considered.** Making the terminal program speak a wire protocol from the start would add code and a second place for a request to fail before a second kind of client exists.

The comparator has no Agent Client Protocol. Choosing it would give other clients a different interface from the one we mean to reproduce.

An asynchronous runtime would require rewriting working synchronous code for a load we do not have.

## Consequences

- The crate split and the folder move go together. Then we split the largest files, bring Session assembly into the engine and finally move the Turn driver. Each step preserves behavior and must pass the same unchanged test suites.
- The folder move changes `apps/cli/build.rs` and [ADR 0012](0012-embed-the-build-commit.md) together. Today `apps/cli/build.rs` sets `GIT_CEILING_DIRECTORIES` to the package's parent folder. From `apps/cli` it must reach the repository root and stop there, so a build of an exported tree still cannot pick up another repository's commit.
- Each blocking call needs a way to interrupt it. The shell's `stop_turn` in `conversation/submit.rs` already signals the request and cancels tool work separately. A server with very many open Sessions would have to reconsider the cost of a thread for each.

## Evidence

None recorded.
