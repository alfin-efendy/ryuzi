// Registry je, ce and oe (chunk-zy0nrb0r.js). Transform the 11.11.2 factory results before
// highlight.js compiles them. Keep the original script and the upstream test run independent.
(() => {
  "use strict";
  const raw = String.raw;

  function declaration(source, guard) {
    const type = raw`(` + guard + raw`(decltype\(auto\)|(?:[a-zA-Z_]\w*::)?[a-zA-Z_]\w*(?:<[^<>]+>)?)[\*&\s]+)`;
    const call = raw`(?:[a-zA-Z_]\w*::)?[a-zA-Z]\w*\s*\(`;
    if (source !== type + "+" + call) return;
    const boundary = raw`(?=[a-zA-Z_])(?:(?=decltype\(auto\))|(?<!` + guard + raw`[a-zA-Z_]\w*?))`;
    return boundary + type + "{1,16}" + call;
  }

  function csharp(source) {
    const id = raw`[a-zA-Z]\w*`;
    const call = id + raw`\s*(<[^=]+>\s*)?\(`;
    const type = "(" + id + "(<" + id + raw`(\s*,\s*` + id + raw`)*>)?(\[\])?\s+)`;
    const limited = call.replace("[^=]+", "[^=]{1,1000}?");
    if (source === call) return limited;
    if (source === type + "+" + call)
      return raw`(?=[a-zA-Z])(?<![a-zA-Z]\w*?)` + type + "{1,12}" + limited;
  }

  function markdown(source) {
    // A fence body admits LF but no other line terminator. Commit to the first link prefix
    // with a lookahead so a failing suffix cannot retry the prefix.
    if (source.startsWith("(\`{3,})") || source.startsWith("(~{3,})"))
      return source.replace(raw`(.|\n)`, raw`[^\r\u2028\u2029]`);
    const suffix = raw`.*?\)`;
    if (source.startsWith(raw`\[.`) && source.includes(raw`\]\(`) && source.endsWith(suffix))
      return raw`\[(?=(` + source.slice(2, -suffix.length) + raw`))\1` + suffix;
  }

  const rules = {
    arduino: s => declaration(s, "(?!struct)"),
    c: s => declaration(s, ""),
    cpp: s => declaration(s, "(?!struct)"),
    csharp,
    css: s => s === "$" ? raw`(?=[\n\r\u2028\u2029])` : undefined,
    handlebars(s) {
      if (s.includes(raw`\[\]|\[[^\]]+\]`))
        return s.replaceAll(raw`[^\]]+`, raw`[^\]]{1,1000}`);
    },
    ini(s) {
      const atom = raw`(?:[A-Za-z0-9_-]+|"(\\"|[^"])*"|'[^']*')`;
      const tail = raw`(\s*\.\s*` + atom + ")";
      const value = raw`(?=\s*=\s*[^#\s])`;
      if (s === atom + tail + "*" + value)
        return raw`(?:(?<![A-Za-z0-9_-])[A-Za-z0-9_-]+|(?<!\\)"(\\"|[^"])*"|'[^']*')`
          + tail + "{0,16}" + value;
    },
    markdown,
    perl(s) {
      if (s.endsWith("[dualxmsipngr]{0,12}") && s.includes(")*?"))
        return s.replaceAll(")*?", "){0,1500}?");
    },
    python(s) {
      if (s.startsWith(raw`\b([1-9](_?[0-9])*|0+(_?0)*)[lLjJ]?`))
        return s.replace("0+", "0");
    },
    ruby(s) {
      if (s.startsWith(raw`<<[-~]?'?(?=`))
        return s.replace(raw`)*?\s*`, raw`){0,1000}?[^\S\n]*`);
    },
    rust(s) {
      if (s === raw`b?r(#*)"(.|\n)*?"\1(?!#)`)
        return s.replace(raw`(.|\n)*`, "[^]{0,10000}");
    },
  };

  function rewrite(root, rule) {
    function substitute(pattern) {
      const replacement = rule(typeof pattern === "string" ? pattern : pattern.source);
      if (replacement === undefined) return pattern;
      try { return new RegExp(replacement); } catch { return pattern; }
    }
    const mutable = mode => mode && typeof mode === "object" && Object.isFrozen(mode)
      ? {...mode} : mode;
    const pending = [root], visited = new Set();
    while (pending.length) {
      const mode = pending.pop();
      if (!mode || typeof mode !== "object" || visited.has(mode)) continue;
      visited.add(mode);
      for (const key of ["begin", "end", "match", "illegal"]) {
        const value = mode[key];
        if (value != null) mode[key] = Array.isArray(value) ? value.map(substitute) : substitute(value);
      }
      for (const key of ["contains", "variants"]) {
        if (!mode[key]) continue;
        mode[key] = mode[key].map(mutable);
        pending.push(...mode[key]);
      }
      if (mode.starts) pending.push(mode.starts = mutable(mode.starts));
    }
    return root;
  }

  return (name, factory) => {
    if (!Object.hasOwn(rules, name)) return factory;
    return core => {
      const grammar = factory(core);
      try { return rewrite(grammar, rules[name]); } catch { return factory(core); }
    };
  };
})()
