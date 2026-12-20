//! Syntax highlighting of reply code blocks and Edit results (R4, ADR 0085): upstream
//! highlight.js 11.11.2, minified as published, run in QuickJS through `rquickjs` on the shell's
//! thread. [`runtime`] runs the scripts within per-call bounds; [`grammars`] holds them, vendored
//! unchanged under `apps/cli/vendor/highlight.js/`; [`registry`] resolves the names a caller asks
//! for and registers each grammar with the grammars it depends on. [`edit`] gives an Edit result's
//! rows their gutters, markers, line backgrounds and changed words, with highlighting on or off,
//! and with it on the syntax colours of their code.

pub(super) mod edit;
// Edit results draw with the bounded tokenizer; ticket 64 draws replies with it. Until then
// part of it only its tests call.
#[cfg_attr(not(test), allow(dead_code))]
mod grammars;
#[cfg_attr(not(test), allow(dead_code))]
pub(super) mod registry;
#[cfg_attr(not(test), allow(dead_code))]
pub(super) mod runtime;
