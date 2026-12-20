// Registry in chunk-zy0nrb0r.js, 2.1.337. Work in JS so lengths and runs use exactly
// the same UTF-16 units, whitespace and case folding as the grammar matcher.
(() => {
  "use strict";
  const ceilings = {asciidoc: 16000, gcode: 20000, http: 8000, nestedtext: 8000, sas: 20000, wren: 20000};
  // E. All six languages with narrower ceilings are also in E.
  const charged = new Set(`
    abnf accesslog ada angelscript applescript arcade arduino asciidoc aspectj autohotkey
    awk bash brainfuck c cal clojure clojure-repl coffeescript cos cpp crmsh crystal csharp css
    dart delphi django dns dockerfile dos dsconfig dts dust elixir erb erlang excel fsharp
    gams gauss gcode go graphql groovy haml handlebars haskell http ini java javascript
    jboss-cli julia julia-repl kotlin latex leaf less livecodeserver livescript llvm markdown
    matlab mipsasm mojolicious monkey moonscript nestedtext nginx nim nix node-repl nsis
    objectivec ocaml parser3 perl pgsql php php-template pony powershell processing profile
    properties protobuf puppet python python-repl qml r reasonml roboconf routeros ruby rust
    sas scala scheme scilab scss shell smali smalltalk sml stan stata stylus swift tap tcl tp
    twig typescript vbnet vbscript vbscript-html verilog wren x86asm xl xml xquery yaml zephir
  `.trim().split(/\s+/));

  // T, q, X. A whitespace run can span line ends. A non-whitespace start consumes all
  // the way to LF, including spaces. Only Markdown without a raw HTML opener gets a discount.
  // Its markers are the characters of the string K, "[`~<", the bracket included.
  function cost(text, language) {
    if (text.length <= 256) return 0;
    const markup = language === "markdown" && !/<(?:script|style)(?=\s|>)/iu.test(text);
    let total = 0;
    for (const [run] of text.matchAll(/\s+|[^\n]+/g)) {
      if (run.length <= 256) continue;
      const factor = markup ? (run.match(/[[`~<]/g) ?? []).length : run.length;
      total += run.length * factor;
    }
    return total;
  }

  // Walk the mode graph in Registry F order, once per object even with recursive languages.
  function* modes(core, name, terminals) {
    const stack = [core.getLanguage(name)], seen = new Set();
    while (stack.length) {
      const mode = stack.pop();
      if (!mode || typeof mode !== "object" || seen.has(mode)) continue;
      seen.add(mode);
      yield mode;
      // uPa stops at the limiting grammar, even when looking for a stronger candidate
      // on another branch. Q (choice width) always descends.
      if (terminals?.has(mode) || (terminals?.size && guessesAll(mode))) continue;
      for (const id of [mode.subLanguage].flat())
        if (typeof id === "string") stack.push(core.getLanguage(id));
      stack.push(...(mode.contains ?? []).flat(), ...mode.variants ?? [], mode.starts);
    }
  }

  function guessesAll(mode) {
    return Array.isArray(mode.subLanguage) && !mode.subLanguage.length;
  }

  // uPa. A language with its own limit stops the search. Otherwise the first ordinary
  // constrained language takes precedence over a Markdown candidate.
  function limiting(core, name) {
    if (charged.has(name)) return name;
    const loaded = new Map();
    // Registry M puts the languages with their own ceilings first.
    for (const id of [...Object.keys(ceilings), ...charged]) {
      const language = core.getLanguage(id);
      if (language) loaded.set(language, id);
    }
    let candidate = name;
    for (const mode of modes(core, name, loaded)) {
      let id = loaded.get(mode);
      if (guessesAll(mode)) {
        id = [...loaded.values()].find(lang => lang !== "markdown") ?? loaded.values().next().value;
      }
      if (!id) continue;
      if (id !== "markdown") return id;
      candidate = id;
    }
    return candidate;
  }

  function grammarCost(language, text) {
    return charged.has(language) ? cost(text, language) : 0;
  }

  // J, Y, cPa and Edit ge (chunk-h3v5g6aa.js).
  function accepts(core, name, text) {
    if (text.length <= 8000 && cost(text) <= 16_000_000) return true;
    const language = limiting(core, name);
    return text.length <= (ceilings[language] ?? 50000) && grammarCost(language, text) <= 16_000_000;
  }
  function lineCost(core, name, line) {
    const text = line + "\n";
    return text.length <= 256 ? 0 : grammarCost(limiting(core, name), text);
  }

  // Q, V. A named sublanguage is not a choice. An empty array tries all loaded grammars.
  // xe.core registers cedar before any other grammar, so the reference counts it as loaded.
  function allowance(core, name, length) {
    const names = core.listLanguages();
    const cap = Math.min(64, names.length + (names.includes("cedar") ? 0 : 1));
    let width = 0;
    for (const {subLanguage} of modes(core, name)) {
      if (!Array.isArray(subLanguage)) continue;
      width = Math.max(width, Math.min(cap, subLanguage.length || cap));
      if (width === cap) break;
    }
    return 4096 + length * (24 + 3 * width);
  }

  // I. highlight.js creates an emitter for every attempted sublanguage, even guesses it
  // discards. They share the call's budget. A post-pass over the winning tree would miss them.
  function emitter(budget) {
    function charge(amount) {
      budget.left -= amount;
      if (budget.left < 0) {
        const error = new Error("tree work exhausted");
        error.name = "HighlightBoundError";
        throw error;
      }
    }
    return class Tree {
      constructor() {
        charge(16);
        this.rootNode = {children: []};
        this.stack = [this.rootNode];
        this.held = this.breaks = this.height = 0;
      }
      grow(depth) {
        this.height = Math.max(depth, this.height);
        if (depth > 32) charge(Infinity);
      }
      openNode(scope) {
        charge(1);
        this.held++;
        this.grow(this.stack.length);
        const node = {scope, children: []};
        this.stack.at(-1).children.push(node);
        this.stack.push(node);
      }
      closeNode() {
        if (this.stack.length > 1) this.stack.pop();
      }
      startScope(scope) { this.openNode(scope); }
      endScope() { this.closeNode(); }
      addText(text) {
        if (!text) return;
        const breaks = (text.match(/\n/g) ?? []).length;
        charge(text.length + breaks * (this.stack.length - 1) ** 2);
        this.held += text.length;
        this.breaks += breaks;
        this.stack.at(-1).children.push(text);
      }
      __addSublanguage(child, language) {
        const depth = this.stack.length + child.height;
        this.grow(depth);
        charge(child.breaks * depth ** 2);
        this.held += child.held;
        this.breaks += child.breaks;
        if (language) child.rootNode.scope = "language:" + language;
        this.stack.at(-1).children.push(child.rootNode);
      }
      finalize() { charge(this.held); }
      // The terminal consumes the tree, never the HTML string.
      toHTML() { return ""; }
    };
  }

  // ee. Reject before opening a tree at zero cost. On tree exhaustion, spend the whole
  // allowance, including when safe mode caught the exception in a sublanguage.
  function bounded(core, language, text) {
    if (!accepts(core, language, text)) return {error: "HighlightLimitError", spent: 0};
    const limit = allowance(core, language, text.length);
    const budget = {left: limit};
    core.configure({__emitter: emitter(budget)});
    try {
      const result = core.highlight(text, {language, ignoreIllegals: true});
      if (result.errorRaised) throw result.errorRaised;
      if (budget.left >= 0) return {tree: result._emitter.rootNode, spent: limit - budget.left};
    } catch (error) {
      if (budget.left >= 0) return {error: String(error), spent: limit - budget.left};
    }
    return {error: "HighlightBoundError", spent: limit};
  }

  return {accepts, allowance, emitter, bounded, lineCost};
})()
