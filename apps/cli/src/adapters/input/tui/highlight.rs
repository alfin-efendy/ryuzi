//! Syntax highlighting of reply code blocks and Edit results (R4, ADR 0085): upstream
//! highlight.js 11.11.2, minified as published, run in QuickJS through `rquickjs` on the shell's
//! thread. [`runtime`] runs the scripts within per-call bounds; [`grammars`] holds them, vendored
//! unchanged under `apps/cli/vendor/highlight.js/`; [`registry`] resolves the names a caller asks
//! for and registers each grammar with the grammars it depends on. [`edit`] gives an Edit result's
//! rows their gutters, markers, line backgrounds and changed words, with highlighting on or off,
//! and with it on the syntax colours of their code. [`reply`] draws a reply's code block in the
//! reference's reply colours.

pub(super) mod edit;
// Edit results (ticket 66) and replies (ticket 64) draw with the bounded tokenizer. What is left
// without a caller outside the tests keeps the allowances below.
#[cfg_attr(not(test), allow(dead_code))]
mod grammars;
#[cfg_attr(not(test), allow(dead_code))]
pub(super) mod registry;
pub(super) mod reply;
#[cfg_attr(not(test), allow(dead_code))]
pub(super) mod runtime;
