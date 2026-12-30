// Ryuzi's own grammar for Cedar policies (R4, ticket 77), written for the published highlight.js
// 11.11.2 core to match the behaviour of the reference's built-in `cedar` (chunk-48dbct1s.js
// `sM`, recorded in tests/fixtures/terminal/cedar-highlighting-120x40.json): its classes and
// their boundaries, not its code; no file of the reference ships with Ryuzi. runtime.rs
// registers it under `cedar` as each engine's core starts, before any other grammar
// (chunk-zy0nrb0r.js `xe.core`).
//
// Classes, by scope: the statement and condition words are keywords; the policy's scope
// variables, `context` and the extension functions are built-ins; the two booleans are
// literals; an `@` followed by word characters is an annotation (`meta`); a word starting with
// a capital is a type, with each `::` that a capitalised word follows; double-quoted strings,
// C numbers and `//` comments use the core's shared modes. Every other character is plain.
export default function cedar(hljs) {
  const words = (...list) => list.join(" ");
  return {
    name: "Cedar",
    aliases: ["cedarpolicy"],
    keywords: {
      keyword: words("permit", "forbid", "when", "unless", "if", "then", "else", "in", "has",
        "like", "is"),
      built_in: words("principal", "action", "resource", "context", "decimal", "ip", "contains",
        "containsAll", "containsAny"),
      literal: words("true", "false"),
    },
    contains: [
      hljs.QUOTE_STRING_MODE,
      hljs.C_NUMBER_MODE,
      hljs.C_LINE_COMMENT_MODE,
      { scope: "meta", begin: /@\w+/ },
      { scope: "type", begin: /\b[A-Z]\w*(?:::[A-Z]\w*)*/ },
    ],
  };
}
