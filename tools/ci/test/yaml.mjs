// Reads the part of YAML that the workflow files use: maps, lists, `[a, b]`, quoted and plain
// text, `|` blocks and comments. Each value is text. Anything else throws, so that a test never
// passes on a file it did not understand.

export function parse(text) {
  const lines = text.split('\n').map((raw, i) => ({ raw, number: i + 1 }))
  let at = 0
  const fail = (line, why) => { throw new Error(`line ${line.number}: ${why}: ${line.raw}`) }
  const indentOf = raw => raw.length - raw.trimStart().length
  const isBlank = raw => /^\s*(#.*)?$/.test(raw)
  const next = () => {
    while (at < lines.length && isBlank(lines[at].raw)) at++
    return lines[at]
  }

  function scalar(source, line) {
    const quoted = /^(?:'((?:[^']|'')*)'|"([^"\\]*)")\s*(?:#.*)?$/.exec(source)
    if (quoted) return quoted[1]?.replaceAll("''", "'") ?? quoted[2]
    const plain = source.replace(/\s+#.*$/, '').trim()
    if (/^['"&*!>|%@`{]/.test(plain) || /:\s/.test(plain)) fail(line, 'not supported')
    if (!plain.startsWith('[')) return plain
    if (!/^\[[^[\]{}'"]*\]$/.test(plain)) fail(line, 'not supported')
    return plain.slice(1, -1).split(',').map(item => item.trim()).filter(Boolean)
  }

  // The lines of a `|` block that are indented more than its key.
  function block(indent) {
    const found = []
    while (at < lines.length && (lines[at].raw.trim() === '' || indentOf(lines[at].raw) > indent)) found.push(lines[at++].raw)
    while (found.at(-1)?.trim() === '') found.pop()
    const margin = Math.min(...found.filter(raw => raw.trim()).map(indentOf))
    return found.map(raw => raw.slice(margin)).join('\n') + '\n'
  }

  function list(indent) {
    const items = []
    for (let line = next(); line && indentOf(line.raw) === indent && /^\s*- /.test(line.raw); line = next()) {
      const rest = line.raw.slice(indent + 2)
      if (/^[\w-]+:(\s|$)/.test(rest)) {
        line.raw = ' '.repeat(indent + 2) + rest
        items.push(map(indent + 2))
      } else {
        at++
        items.push(scalar(rest, line))
      }
    }
    return items
  }

  function map(indent) {
    const found = {}
    for (let line = next(); line && indentOf(line.raw) >= indent; line = next()) {
      const entry = /^\s*([\w-]+):(?:\s+(.*))?$/.exec(line.raw)
      if (!entry || indentOf(line.raw) !== indent) fail(line, 'not supported')
      const [, key, rest = ''] = entry
      if (Object.hasOwn(found, key)) fail(line, 'a second key of this name')
      at++
      if (rest === '|') found[key] = block(indent)
      else if (rest && !rest.startsWith('#')) found[key] = scalar(rest, line)
      else {
        const child = next()
        if (!child || indentOf(child.raw) <= indent) found[key] = ''
        else found[key] = /^\s*- /.test(child.raw) ? list(indentOf(child.raw)) : map(indentOf(child.raw))
      }
    }
    return found
  }

  const result = map(0)
  if (next()) fail(next(), 'not supported')
  return result
}
