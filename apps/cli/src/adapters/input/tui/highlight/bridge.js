// Ryuzi's wrapper around the published highlight.js 11.11.2 (ADR 0085), kept apart from the
// vendored scripts. runtime.rs evaluates it once in each engine, before the core, and keeps the
// object it returns; nothing of it is put where the scripts can reach it but `console`.
((adapt, work) => {
  "use strict";
  // The core logs through `console`, which the engine does not have: its messages go nowhere.
  const quiet = () => {};
  globalThis.console = { log: quiet, info: quiet, warn: quiet, error: quiet, debug: quiet };
  let hljs = null;
  return {
    // The default export of es/core.min.js.
    core(instance) {
      hljs = instance;
    },
    // A grammar's definition function, the default export of its script. A definition that
    // throws is not registered: debug mode makes registerLanguage pass the error on instead of
    // registering a plain-text stand-in under the grammar's name.
    register(name, grammar, reference) {
      hljs.debugMode();
      try {
        hljs.registerLanguage(name, reference ? adapt(name, grammar) : grammar);
      } finally {
        hljs.safeMode();
      }
    },
    // The text comes in as a value and is only matched, never evaluated. Its scope tree goes out
    // as JSON: each node with its scope, if any, and its children, unmerged text leaves and nodes
    // in text order. An error the core caught is passed on.
    lineCost(language, line) {
      return work.lineCost(hljs, language, line);
    },
    tokenize(text, language, reference) {
      if (reference) return JSON.stringify(work.bounded(hljs, language, text));
      const result = hljs.highlight(text, { language, ignoreIllegals: true });
      if (result.errorRaised) throw result.errorRaised;
      return JSON.stringify({tree: result._emitter.rootNode, spent: 0});
    },
  };
})
