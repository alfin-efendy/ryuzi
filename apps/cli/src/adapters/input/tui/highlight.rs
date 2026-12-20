//! Syntax highlighting of reply code blocks and Edit results (R4, ADR 0085): upstream
//! highlight.js 11.11.2, minified as published, run in QuickJS through `rquickjs` on the shell's
//! thread. [`runtime`] runs the scripts within per-call bounds; [`grammars`] holds them, vendored
//! unchanged under `apps/cli/vendor/highlight.js/`; [`registry`] resolves the names a caller asks
//! for and registers each grammar with the grammars it depends on. [`edit`] gives an Edit result's
//! rows their gutters, markers, line backgrounds and changed words, with highlighting on or off.
//! [`reply`] draws a reply's code block in the reference's reply colours.

pub(super) mod edit;
// Only the tests call the unbounded tokenizer and the line costs of Edit results (ticket 66).
#[cfg_attr(not(test), allow(dead_code))]
mod grammars;
#[cfg_attr(not(test), allow(dead_code))]
pub(super) mod registry;
pub(super) mod reply;
#[cfg_attr(not(test), allow(dead_code))]
pub(super) mod runtime;
