//! Syntax highlighting of reply code blocks and Edit results (R4, ADR 0085): upstream
//! highlight.js 11.11.2, minified as published, run in QuickJS through `rquickjs` on the shell's
//! thread. [`runtime`] runs the scripts within per-call bounds; [`grammars`] holds them, vendored
//! unchanged under `apps/cli/vendor/highlight.js/`; [`registry`] resolves the names a caller asks
//! for and registers each grammar with the grammars it depends on.

mod grammars;
pub(super) mod registry;
pub(super) mod runtime;
