#!/usr/bin/env node
// Writes the scope paths that upstream highlight.js gives the twelve blocks of case (f), the data
// the registry's tests check Ryuzi's highlighter against
// (apps/cli/src/adapters/input/tui/highlight/registry/case-f-upstream.json).
//
// It runs the vendored 11.11.2 scripts (apps/cli/vendor/highlight.js) in Node, not in Ryuzi's
// engine, and walks each scope tree itself: each text leaf as the core emitted it, unmerged, with
// the scopes of the nodes it is in, outermost first. The blocks share one highlighter and go in the
// recording's order; each first registers its grammar and the grammars it depends on, once.
//
//   node tools/highlight-case-f/walk.mjs [batch.jsonl] > apps/cli/src/adapters/input/tui/highlight/registry/case-f-upstream.json
//
// Given the measurement's batch file (research/highlighting-measurements.md, section 8), it also
// compares each block's leaves with the batch's line of the same index and fails on a difference.
import { readFileSync } from 'node:fs'

const root = new URL('../../', import.meta.url)
const read = path => readFileSync(new URL(path, root), 'utf8')
const load = async path =>
  (await import('data:text/javascript;base64,' + Buffer.from(read(path)).toString('base64'))).default

// Each fence's grammar and what it registers, in order (research/highlighting-engine.md, "The
// recorded case").
const GRAMMARS = {
  rust: ['rust', ['rust']],
  typescript: ['typescript', ['typescript', 'css', 'graphql', 'xml', 'handlebars', 'javascript']],
  javascript: ['javascript', ['javascript', 'css', 'graphql', 'xml', 'handlebars']],
  python: ['python', ['python']],
  json: ['json', ['json']],
  bash: ['bash', ['bash']],
  markdown: ['markdown', ['markdown', 'xml', 'css', 'handlebars', 'javascript', 'graphql']],
  yaml: ['yaml', ['yaml', 'ruby']],
  toml: ['ini', ['ini']],
  html: ['xml', ['xml', 'css', 'handlebars', 'javascript', 'graphql']],
  css: ['css', ['css']],
  go: ['go', ['go']],
}

const hljs = await load('apps/cli/vendor/highlight.js/es/core.min.js')
hljs.debugMode()
const blocks = JSON.parse(read('tests/fixtures/terminal/custom-themes-and-highlighting-120x40.json'))
  .codeHighlighting.blocks

const out = []
for (const { language, code } of blocks) {
  const [canonical, registrations] = GRAMMARS[language]
  for (const name of registrations) {
    if (!hljs.getLanguage(name)) {
      hljs.registerLanguage(name, await load(`apps/cli/vendor/highlight.js/es/languages/${name}.min.js`))
    }
  }
  const result = hljs.highlight(code, { language: canonical, ignoreIllegals: true })
  const leaves = []
  const walk = (node, path) => {
    const inner = node.scope ? [...path, node.scope] : path
    for (const child of node.children) {
      if (typeof child === 'string') leaves.push([child, inner])
      else walk(child, inner)
    }
  }
  walk(result._emitter.rootNode, [])
  if (leaves.map(([text]) => text).join('') !== code) throw new Error(`${language}: the leaves lost text`)
  out.push({ language, canonical, leaves })
}

const batch = process.argv[2]
if (batch) {
  const lines = readFileSync(batch, 'utf8').split('\n')
  out.forEach(({ language, leaves }, at) => {
    if (JSON.stringify(leaves) !== JSON.stringify(JSON.parse(lines[at]))) {
      throw new Error(`${language}: differs from line ${at + 1} of ${batch}`)
    }
  })
  console.error(`${out.length} blocks equal to lines 1 to ${out.length} of ${batch}`)
}

const block = ({ language, canonical, leaves }) =>
  `  {\n    "language": ${JSON.stringify(language)},\n    "canonical": ${JSON.stringify(canonical)},\n` +
  `    "leaves": [\n${leaves.map(leaf => `      ${JSON.stringify(leaf)}`).join(',\n')}\n    ]\n  }`
process.stdout.write(`[\n${out.map(block).join(',\n')}\n]\n`)
