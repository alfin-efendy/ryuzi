(name, core, factory) => {
  "use strict";
  function expect(ok, detail) {
    if (!ok) throw new Error(name + ": " + detail);
  }

  if (name === "reach") {
    const root = {}, nested = {}, markdown = {}, other = {};
    const languages = { other, root, nestedtext: nested, markdown };
    const registry = { getLanguage: id => languages[id] };
    root.contains = [{variants: [{starts: {subLanguage: ["markdown", "other"]}}]}];
    other.contains = [root, {subLanguage: "nestedtext"}];
    const short = "a\n".repeat(4000);
    expect(work.accepts(registry, "root", short), "8000");
    expect(!work.accepts(registry, "root", short+"x"), "reachable nestedtext");
    expect(!work.accepts(registry, "root", "x".repeat(4001)), "expensive short line");
    expect(work.accepts(registry, "markdown", "x".repeat(4001)), "own rule first");
    other.contains.pop();
    markdown.contains = [nested];
    expect(work.accepts(registry, "root", "x".repeat(4001)), "only Markdown");
    other.subLanguage = [];
    expect(!work.accepts(registry, "root", short+"x"), "all loaded languages");
    return;
  }

  if (name === "width") {
    const a = {subLanguage: "b"}, b = {subLanguage: ["a", "b", "c"]};
    // One registered grammar and the cedar grammar the reference registers at startup.
    const registry = {getLanguage: id => ({a,b})[id], listLanguages: () => ["a"]};
    expect(work.allowance(registry, "a", 10) === 4396, "two loaded");
    registry.listLanguages = () => Array(100);
    expect(work.allowance(registry, "a", 10) === 4426, "three choices");
    b.subLanguage = [];
    expect(work.allowance(registry, "a", 10) === 6256, "cap 64");
    return;
  }

  if (name === "http") {
    // xe.core registers gol.cedar before any grammar, so the reference counts cedar among the
    // loaded languages: http, which guesses among all of them, has two choices here.
    core.registerLanguage("http", factory);
    expect(work.allowance(core, "http", 10) === 4096 + 10 * (24 + 3 * 2), "cedar is loaded");
    return;
  }

  if (name === "tree") {
    // I: two constructors 32, opens 2, child text 3 + 1, finish 4, graft 9,
    // parent text 1 + 1, finish 6. The graft itself adds no held node.
    for (const left of [59, 58]) {
      const budget = {left};
      const Tree = work.emitter(budget);
      let error;
      try {
        const parent = new Tree(), child = new Tree();
        parent.startScope("outer");
        child.startScope("inner");
        child.addText("😀\n");
        child.finalize();
        parent.__addSublanguage(child, "css");
        parent.addText("\n");
        parent.finalize();
      } catch (e) { error = e.name; }
      expect(left === 59 ? !error && budget.left === 0 : error === "HighlightBoundError",
             "graft, remaining " + budget.left);
    }
    return;
  }

  if (name === "fields") {
    const frozen = Object.freeze({match: ["$", /x/], illegal: /$/});
    const root = {begin: "$", variants: [frozen], starts: {end: /$/}};
    root.contains = [root];
    const mode = adapt("css", () => root)(core);
    for (const re of [mode.begin, mode.variants[0].match[0], mode.variants[0].illegal, mode.starts.end])
      expect(!new RegExp(re).test("") && new RegExp(re).test("\r"), "line ending");
    expect(mode.variants[0].match[1].source === "x" && frozen.match[0] === "$", "frozen mode");
    return;
  }

  // Collect the actual expression sources, including array members, without compiling the modes.
  function sources(root) {
    const seen = new Set(), result = new Set();
    function visit(mode) {
      if (!mode || typeof mode !== "object" || seen.has(mode)) return;
      seen.add(mode);
      for (const field of ["begin", "end", "match", "illegal"])
        for (const re of [mode[field] ?? []].flat()) result.add(re.source ?? re);
      [...mode.contains ?? [], ...mode.variants ?? [], mode.starts].forEach(visit);
    }
    visit(root);
    return result;
  }
  const original = sources(factory(core));
  const changed = [...sources(adapt(name, factory)(core))].filter(re => !original.has(re));
  const count = {csharp: 2, handlebars: 2, markdown: 6, perl: 9}[name] ?? 1;
  expect(changed.length === count, "expected " + count + " substitutions, saw " + changed.length);
  const matches = text => changed.some(re => new RegExp("^(?:" + re + ")").test(text));
  function cap(n, example) {
    expect(matches(example(n)) && !matches(example(n+1)), "cap " + n);
  }
  switch (name) {
    case "arduino": case "cpp": case "c":
      cap(16, n => "a ".repeat(n)+"f(");
      expect(matches("struct f(") === (name === "c"), "struct");
      break;
    case "csharp":
      cap(12, n => "a ".repeat(n)+"f(");
      cap(1000, n => "f<"+"a".repeat(n)+">(");
      break;
    case "css": expect(matches("\u2028") && !matches(""), "line separator"); break;
    case "handlebars": cap(1000, n => "["+"a".repeat(n)+"]"); break;
    case "ini": cap(16, n => "a.".repeat(n)+"key = 1"); break;
    case "markdown":
      expect(matches("~~~a\n~~~") && !matches("~~~a\r~~~"), "fence");
      expect(changed.filter(re => re.includes("(?=")).length === 4 && matches("[a](b)"), "links");
      break;
    case "perl": cap(1500, n => "qr{"+"a".repeat(n)+"}"); break;
    case "python": expect(matches("00_0j") && !changed[0].includes("0+"), "leading zero"); break;
    case "ruby": cap(1000, n => "<<END\n"+"x\n".repeat(n)+"END"); break;
    case "rust": cap(10000, n => 'r#"'+"a".repeat(n)+'"#'); break;
  }
}
