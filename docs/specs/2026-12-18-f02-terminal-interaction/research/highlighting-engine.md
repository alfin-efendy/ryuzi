# How the reference highlights reply blocks and Edit diffs

Both paths call `highlight` with an explicit language. A reply passes the whole block. An Edit passes one line at a time. The built-in set has 187 grammars. Registry `ce` changes patterns before the engine sees them, including the TOML pattern in case (f).

[Ticket 55](../tickets/55-highlighting-engine.md) leaves the choice open. [R4](../spec.md) covers highlighting and its controls. The [R4 ledger row](../ledger.md) records the controls and the remaining gap in Edit colours when highlighting is off. The syntax highlighting entry in `D:/ryuzi-probes/orchestrator/drive/state/f02/to-ticket-notes.md` identifies the engine as highlight.js and separates the two palettes.

## The engine in the bundle

File names starting with `chunk-` refer to `D:/Documents/repo/reference/claude-code-2.1.337/modules/`. These are the source keys for the tables and the comparison below.

| Source | File | Symbols |
| --- | --- | --- |
| Engine | `chunk-3w7d04eb.js` | `De as Highlighter`, `registerLanguage`, `highlight`, `highlightAuto`, `read`, `guess` |
| Binding | `chunk-2w4zbf54.js` | `loadCore`, `loaders`, `INo`, `MVe`, `TLl` |
| Registry | `chunk-zy0nrb0r.js` | `xe.core`, `ensureLanguage`, `ept`, `je`, `ce`, `oe` |
| Names | `chunk-48dbct1s.js` | `q5t`, `kVn`, `VXd`, `gol`, `sM` |
| Grammars | `chunk-93xhqc1p.js` | `GE as LOADERS` and the `ge(function` bodies it selects |
| Message | `chunk-jqy333nh.js` | `bf`, `Vr`, `yi`, `mr`, `ur` |
| Markdown | `chunk-8ztk2q1k.js` | `Z5`, `Pt`, `case"code"` |
| Reply | `chunk-gkny85dr.js` | `Kle`, `T`, `H`, `b`, `S`, `m`, `d` |
| Edit | `chunk-h3v5g6aa.js` | `xNo`, `Q.buildRows`, `de`, `ge`, `Ie`, `fe`, `Le`, `ae` |
| Recording | `tests/fixtures/terminal/custom-themes-and-highlighting-120x40.json` | `codeHighlighting.blocks`, `edits`, `variants[].steps` |

The Engine header says `Version: 2.1.337` beside the Anthropic notice. That identifies the comparator. Searches for `highlight.js` and `versionString` in Engine, Binding, Registry, Names and Grammars found no upstream version. Engine `D` uses the prefix `hljs-`. Binding loads `Highlighter` directly.

### Reply blocks

1. Message `bf` passes `null` when `syntaxHighlightingDisabled` is set. Otherwise it gets `Kle()`. `Vr` calls `yi` to visit the code fences in order. `mr` remembers the result per fence. For `Qe()` with `streamed` present, `bf` restricts highlighting to its `Dr` test or the `Br` set. The cache in `chunk-tayyysaj.js` `fTn` charges the saved work even on a hit.
2. Markdown `Pt` tests the complete `lang` with `supportsLanguage`, then its leading match for `/^[\w.+#-]+/`. A failed full lookup prints the original label dimly, even if the prefix works. With no match it selects `plaintext`. Message `mr` returns that text unchanged. With highlighting disabled, `Pt` prints a dim nonempty label and the text.
3. A fence without a label takes an earlier branch in `Pt`. It applies `di("permission",t)` to the nonblank runs matched by `/\S(?:.*\S)?/g`. An unlabelled indented block reaches `plaintext`.
4. Reply `H` and `b` use Binding `MVe` to resolve the language. `b` passes the entire text to `highlight` with `language:n,ignoreIllegals:!0` through `TLl` when given a work budget, otherwise through `INo`. It walks `.tree`. Missing language, colour level zero, failed resolution or an exception returns the original text.

### Edit diffs

`chunk-nvn26ctv.js` `zTe` skips `ve` for `skipHighlighting`, `syntaxHighlightingDisabled` or `Qe()`. Edit `ANo` and `xNo` also gate the diff renderer on `CLAUDE_CODE_SYNTAX_HIGHLIGHT`.

Edit `de` tries `ee` with the basename and the part before the first dot. It recognises `Dockerfile`, `Makefile`, `Rakefile`, `Gemfile` and `CMakeLists`. Next it tries the extension through `MVe`. After an optional byte order mark, it checks the first line for a shebang containing `bash`, `/sh`, `python`, `node`, `ruby` or `perl`, then `<?php` or `<?xml`. Unresolved input stays plain.

Edit `Q.buildRows` calls `ge` for context and additions except broken-row continuations marked by `DJ` on additions. `ge` appends a newline. On a cache miss `Ie` calls `INo().highlight(t,{language:n,ignoreIllegals:!0})` on that line. It flattens `.tree` without carrying a parser frame across lines. A thrown exception clears `e.lang` for the remaining lines. Removals and backslash notes bypass `ge`.

Neither caller uses `highlightAuto`. A search for that symbol in Message, Markdown, Reply and Edit found no call. Engine `highlight` throws `Unknown language` on a failed lookup. Engine `I.flush` and `De.read` can still call `guess` for a `subLanguage` array. An empty array, as in Grammars `http`, lets it consider the loaded languages. A missing named sublanguage leaves the text plain.

### Limits

Registry `J`, `Y`, `cPa` and `uPa` check JavaScript string lengths in UTF-16 code units. The fast path accepts up to `P` (8,000) when `T` stays within `I7r`. Otherwise `uPa` also checks reachable grammars. Registry `x` and `h` give the following ceilings for the selected grammar.

| Grammar | Maximum length |
| --- | --- |
| `http`, `nestedtext` | 8,000 |
| `asciidoc` | 16,000 |
| `gcode`, `sas`, `wren` | 20,000 |
| Default | 50,000 |

- Registry `dPa` charges grammars in `E` for matches of `/\s+|[^\n]+/g` longer than `cuo` (256). `T` normally sums squared lengths. For Markdown without a `script` or `style` opener matching `Z`, `q` and `X` multiply each length by its count of `[`, backticks, tildes and `<` (Registry `K`). Above `I7r` (16,000,000), `J` can throw `HighlightLimitError`.
- Registry `I`, `V` and `ee` also bound tree work. `V` allows `4096 + length × (24 + 3 × g)`, where `g` caps the widest sublanguage choice at the loaded language count and 64. `I` charges for text, nodes and line breaks at depth. Height above 32 exhausts the budget. `HighlightBoundError` and `HighlightLimitError` reach the caller's fallback.
- Message `mr` starts with Registry `$Sc = H + x × v` (4,096 + 50,000 × 24). Once the balance reaches zero, later uncached blocks stay plain. With colour enabled it shows `ur` once, “Syntax highlighting stops here. This message has more code than is highlighted at once.”
- Edit `Q.buildRows` first calls `chunk-8330a729.js` `dEt`. It truncates around `pBe` (2,000), adjusting for `DJ`, `Y8e` and the cut boundary. `G$t` marks the omitted tail. Edit `ge` accumulates `dPa` across the hunk and leaves positive-cost lines plain once the sum exceeds `I7r`. A later zero-cost line can still receive colour.

I found no fixed line-count cutoff in Message `mr`, Reply `b` or Edit `ge`. In `chunk-nvn26ctv.js`, `IJt=500` selects a layout after `ve` has already failed or been skipped.

## The grammars

Registry `xe.core` registers `gol.cedar` immediately. `ensureLanguage` registers the 186 possible `GE` entries on demand and follows `VXd` dependencies. Engine `registerLanguage` receives these names at runtime. Searching Engine for `registerLanguage(` found the method, no literal list of calls. Registry `addPluginLanguage` accepts additional names at runtime. The counts exclude plugins.

Grammars and Names declare 180 alias entries with 178 distinct spellings. Names `kVn` plus `cedarpolicy` resolve 190 distinct aliases. Registry `ept` lowercases the input and checks `q5t` before `kVn`. `ensureLanguage` also checks the engine, which covers `cedarpolicy`.

- † marks duplicate declarations. `kVn` sends `ls` to `livescript` and `ml` to `sml`. Engine `registerAliases` alone writes the last registration into a map.
- ∗ marks aliases added by `kVn` for `delphi`, `php` and `sql`. The total counts each resolvable spelling once.

### How to read the inventory

`node --expose-internals .agent-work/count.cjs` used the syntax parser in Node to read each named file separately. It followed `GE` to each factory and checked the names against `q5t`. Characters count Unicode code points inside each module wrapper, including local helpers and the export assignment. Cedar counts the `sM` arrow expression. The total excludes the shared engine, wrappers, registry and loader table. Package size still needs measuring.

Each mark counts a grammar once. The script inspected properties, assignments, regular expression literals and decoded strings. It included the shared helpers below and Registry `ce` replacements. It did not run the factories. These are source requirements, so a mark does not mean the recording exercised that branch. A sublanguage has its own row. Scalar `beginScope` values (`"meta"` in `php` and `"punctuation"` in `twig`) do not count as maps.

| Column | What the script counted | Grammars |
| --- | --- | ---: |
| A | Look-ahead, including `lookahead`, `beginKeywords`, `beforeMatch`, Engine `S` comment helpers and `REGEXP_MODE` | 174 |
| B | Look-behind in Registry `ce` replacements (`L`, `ie`, `pe`). Searching Grammars for `(?<=` and `(?<!` found neither | 5 |
| R | Numeric back-references in patterns | 8 |
| O | `on:begin` functions, including `SHEBANG` and `END_SAME_AS_BEGIN` | 16 |
| E | `on:end` functions, including `END_SAME_AS_BEGIN` | 9 |
| S | `subLanguage` | 33 |
| M | Begin capture maps. ● marks the 8 with explicit `beginScope` maps. × marks other `scope` or `className` maps that Engine `L.stateOf` passes to `painted` | 37 |
| D | `endScope` maps. Grammars `php` and `twig` use strings `"meta"` and `"template-tag"` respectively | 0 |
| V | `variants`, including assignments in `groovy` and `ini` | 101 |
| T | `starts`, including modes generated by Engine `Pe` for `beforeMatch` | 42 |
| P | `endsWithParent` | 28 |
| I | `illegal`, including Engine `X` string modes, excluding explicit `illegal:null` overrides | 141 |
| K | Keyword tables, including those implied by `beginKeywords` in Engine `L.stateOf` | 156 |

| Grammar | Aliases | Characters | A | B | R | O | E | S | M | D | V | T | P | I | K |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `abnf` | — | 649 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `accesslog` | — | 733 |  |  |  |  |  |  |  |  |  |  |  | × | × |
| `actionscript` | `as` | 1429 | × |  |  |  |  |  | × |  |  |  |  | × | × |
| `ada` | — | 2223 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `angelscript` | `asc` | 1649 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `apache` | `apacheconf` | 946 | × |  |  |  |  |  |  |  |  | × |  | × | × |
| `applescript` | `osascript` | 2482 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `arcade` | — | 4805 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `arduino` | `ino` | 10627 | × | × |  | × | × |  | × |  | × |  | × | × | × |
| `armasm` | `arm` | 3329 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `asciidoc` | `adoc` | 2373 | × |  | × |  |  | × |  |  | × |  |  |  |  |
| `aspectj` | — | 2609 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `autohotkey` | `ahk` | 872 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `autoit` | — | 11642 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `avrasm` | — | 1936 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `awk` | — | 737 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `axapta` | `x++` | 1629 | × |  |  |  |  |  | × |  | × |  |  | × | × |
| `bash` | `sh` `zsh` | 3148 | × |  |  | × | × |  | × |  | × | × |  |  | × |
| `basic` | — | 1832 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `bnf` | — | 255 | × |  |  |  |  |  |  |  |  |  |  | × |  |
| `brainfuck` | `bf` | 411 | × |  |  |  |  |  |  |  |  |  |  |  |  |
| `c` | `h` | 4183 | × | × |  | × | × |  |  |  | × |  |  | × | × |
| `cal` | — | 1156 | × |  |  |  |  |  | × |  |  |  |  | × | × |
| `capnproto` | `capnp` | 749 | × |  |  |  |  |  | × |  | × |  |  | × | × |
| `ceylon` | — | 1203 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `clean` | `icl` `dcl` | 570 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `clojure` | `clj` `edn` | 4322 | × |  |  |  |  |  |  |  | × | × | × | × | × |
| `clojure-repl` | — | 160 |  |  |  |  |  | × |  |  |  | × |  |  |  |
| `cmake` | `cmake.in` | 2426 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `coffeescript` | `coffee` `cson` `iced` | 3140 | × |  |  |  |  | × | × |  | × | × |  | × | × |
| `coq` | — | 4261 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `cos` | `cls` | 1295 | × |  |  |  |  | × |  |  | × |  |  |  | × |
| `cpp` | `cc` `c++` `h++` `hpp` `hh` `hxx` `cxx` | 6055 | × | × |  | × | × |  | × |  | × |  | × | × | × |
| `crmsh` | `crm` `pcmk` | 1551 | × |  |  |  |  |  |  |  |  | × |  | × | × |
| `crystal` | `cr` | 3937 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `csharp` | `cs` `c#` | 4021 | × | × | × |  |  |  |  |  | × |  |  | × | × |
| `csp` | — | 499 |  |  |  |  |  |  |  |  |  |  |  |  | × |
| `css` | — | 13240 | × |  |  |  |  |  |  |  | × |  | × | × | × |
| `d` | — | 2559 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `dart` | — | 2213 | × |  |  |  |  | × |  |  | × |  |  | × | × |
| `delphi` | `dpr` `dfm` `pas` `pascal` `freepascal`∗ `lazarus`∗ `lpr`∗ `lfm`∗ | 2323 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `diff` | `patch` | 496 |  |  |  |  |  |  |  |  | × |  |  |  |  |
| `django` | `jinja` | 1737 | × |  |  |  |  | × |  |  |  | × | × | × | × |
| `dns` | `bind` `zone` | 1783 | × |  |  |  |  |  |  |  |  |  |  |  | × |
| `dockerfile` | `docker` | 398 | × |  |  |  |  | × |  |  |  | × |  | × | × |
| `dos` | `bat` `cmd` | 1349 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `dsconfig` | — | 555 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `dts` | — | 1395 | × |  |  |  |  |  | × |  | × |  |  | × | × |
| `dust` | `dst` | 420 |  |  |  |  |  | × |  |  |  | × | × | × | × |
| `ebnf` | — | 361 | × |  |  |  |  |  |  |  | × |  |  | × |  |
| `elixir` | `ex` `exs` | 2571 | × |  |  |  |  |  |  |  | × |  |  |  | × |
| `elm` | — | 1145 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `erb` | — | 180 | × |  |  |  |  | × |  |  |  |  |  |  |  |
| `erlang` | `erl` | 2545 | × |  | × |  |  |  |  |  | × | × | × | × | × |
| `erlang-repl` | — | 758 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `excel` | `xlsx` `xls` | 5583 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `fix` | — | 365 |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `flix` | — | 633 | × |  |  |  |  |  |  |  | × |  |  |  | × |
| `fortran` | `f90` `f95` | 5703 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `fsharp` | `fs` `f#` | 4118 | × |  |  |  |  |  | ● |  | × |  |  | × | × |
| `gams` | `gms` | 2902 | × |  |  |  |  |  |  |  | × |  | × | × | × |
| `gauss` | `gss` | 12920 | × |  |  |  |  |  |  |  | × |  | × | × | × |
| `gcode` | `nc` | 1297 | × |  |  | × |  |  |  |  | × |  |  | × | × |
| `gherkin` | `feature` | 502 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `glsl` | — | 8289 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `go` | `golang` | 1396 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `golo` | — | 610 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `gradle` | — | 1824 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `graphql` | `gql` | 706 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `groovy` | — | 1575 | × |  |  | × |  |  | × |  | × |  |  | × | × |
| `haml` | — | 1050 | × |  |  |  |  | × |  |  |  |  | × | × |  |
| `handlebars` | `hbs` `html.hbs` `html.handlebars` `htmlbars` | 2188 | × |  |  |  |  | × |  |  |  | × |  | × | × |
| `haskell` | `hs` | 2192 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `haxe` | `hx` | 2150 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `hsp` | — | 3337 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `http` | `https` | 869 | × |  |  |  |  | × |  |  |  | × | × | × |  |
| `hy` | `hylang` | 2947 | × |  |  | × |  |  |  |  |  | × | × | × | × |
| `inform7` | `i7` | 634 |  |  |  |  |  |  |  |  |  |  |  |  | × |
| `ini` | `toml` | 935 | × | × |  |  |  |  |  |  | × | × |  | × |  |
| `irpf90` | — | 4701 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `java` | `jsp` | 3002 | × |  |  |  |  |  | × |  | × |  |  | × | × |
| `javascript` | `js` `jsx` `mjs` `cjs` | 6998 | × |  |  | × |  | × | × |  | × | × |  | × | × |
| `jboss-cli` | `wildfly-cli` | 850 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `json` | `jsonc` | 405 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `julia` | — | 4058 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `julia-repl` | `jldoctest` | 189 | × |  |  |  |  | × |  |  |  | × |  |  |  |
| `kotlin` | `kt` `kts` | 3315 | × |  |  |  |  |  | ● |  | × | × | × | × | × |
| `lasso` | `ls`† `lassoscript` | 3007 | × |  |  |  |  |  |  |  | × | × |  | × | × |
| `latex` | `tex` | 3442 | × |  |  | × | × |  |  |  | × | × |  |  | × |
| `ldif` | — | 209 | × |  |  |  |  |  |  |  |  |  |  |  |  |
| `leaf` | — | 667 | × |  |  |  |  |  | × |  |  | × |  |  |  |
| `less` | — | 14262 | × |  |  |  |  |  |  |  | × | × | × | × | × |
| `lisp` | — | 1477 | × |  |  | × |  |  |  |  | × |  | × | × | × |
| `livecodeserver` | — | 8173 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `livescript` | `ls` | 3737 | × |  |  |  |  | × | × |  | × | × |  | × | × |
| `llvm` | — | 2707 | × |  |  |  |  |  |  |  | × |  |  |  | × |
| `lsl` | — | 11856 | × |  |  |  |  |  |  |  | × |  |  | × |  |
| `lua` | `pluto` | 1886 | × |  |  |  |  |  |  |  |  |  | × | × | × |
| `makefile` | `mk` `mak` `make` | 1038 | × |  |  |  |  |  |  |  | × |  |  |  | × |
| `markdown` | `md` `mkdown` `mkd` | 2071 | × |  | × |  |  | × |  |  | × |  |  |  |  |
| `matlab` | — | 2228 | × |  |  |  |  |  |  |  | × | × |  | × | × |
| `mel` | — | 16495 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `mercury` | `m` `moo` | 2022 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `mipsasm` | `mips` | 2416 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `mizar` | — | 690 | × |  |  |  |  |  |  |  |  |  |  |  | × |
| `mojolicious` | — | 271 |  |  |  |  |  | × |  |  |  |  |  |  |  |
| `monkey` | — | 1459 | × |  |  |  |  |  | × |  | × |  |  | × | × |
| `moonscript` | `moon` | 1721 | × |  |  |  |  |  |  |  | × | × | × | × | × |
| `n1ql` | — | 3534 | × |  |  |  |  |  |  |  |  |  |  |  | × |
| `nestedtext` | `nt` | 535 | × |  |  |  |  |  | × |  | × |  |  |  |  |
| `nginx` | `nginxconf` | 1488 | × |  |  |  |  |  |  |  | × | × | × | × | × |
| `nim` | — | 1652 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `nix` | `nixos` | 3576 | × |  |  |  |  | × | ● |  | × | × |  |  | × |
| `node-repl` | — | 211 | × |  |  |  |  | × |  |  | × | × |  |  |  |
| `nsis` | — | 6309 | × |  |  |  |  |  | × |  | × |  |  | × | × |
| `objectivec` | `mm` `objc` `obj-c` `obj-c++` `objective-c++` | 2812 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `ocaml` | `ml`† | 1212 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `openscad` | `scad` | 1257 | × |  |  |  |  |  |  |  |  |  |  |  | × |
| `oxygene` | — | 1854 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `parser3` | — | 521 | × |  |  |  |  | × |  |  |  |  |  |  |  |
| `perl` | `pl` `pm` | 4647 | × |  | × |  |  | × |  |  | × |  | × |  | × |
| `pf` | `pf.conf` | 1258 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `pgsql` | `postgres` `postgresql` | 18991 | × |  |  | × | × | × |  |  | × |  | × | × | × |
| `php` | `php3`∗ `php4`∗ `php5`∗ `php6`∗ `php7`∗ `php8`∗ | 6335 | × |  |  | × | × |  | × |  | × | × |  | × | × |
| `php-template` | — | 403 |  |  |  |  |  | × |  |  |  |  |  |  |  |
| `plaintext` | `text` `txt` | 98 |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `pony` | — | 944 | × |  |  |  |  |  |  |  |  |  |  |  | × |
| `powershell` | `pwsh` `ps` `ps1` | 4394 | × |  |  |  |  |  |  |  | × |  |  |  | × |
| `processing` | `pde` | 4291 | × |  |  |  |  |  | × |  | × |  |  | × | × |
| `profile` | — | 464 |  |  |  |  |  |  |  |  |  |  |  | × | × |
| `prolog` | — | 653 | × |  |  |  |  |  |  |  | × |  |  | × |  |
| `properties` | — | 644 | × |  |  |  |  |  |  |  | × | × |  | × |  |
| `protobuf` | `proto` | 663 | × |  |  |  |  |  | × |  |  |  |  | × | × |
| `puppet` | `pp` | 4110 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `purebasic` | `pb` `pbi` | 1569 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `python` | `py` `gyp` `ipython` | 3627 | × |  |  |  |  |  | × |  | × |  | × | × | × |
| `python-repl` | `pycon` | 210 | × |  |  |  |  | × |  |  | × | × |  |  |  |
| `q` | `k` `kdb` | 1120 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `qml` | `qt` | 2787 | × |  |  |  |  | × |  |  | × | × |  | × | × |
| `r` | — | 2899 | × |  |  | × | × |  | × |  | × | × |  |  | × |
| `reasonml` | `re` | 1430 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `rib` | — | 1271 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `roboconf` | `graph` `instances` | 710 | × |  |  |  |  |  |  |  |  | × |  | × | × |
| `routeros` | `mikrotik` | 2561 | × |  |  |  |  |  |  |  | × |  | × | × | × |
| `rsl` | — | 1264 | × |  |  |  |  |  | × |  |  |  |  | × | × |
| `ruby` | `rb` `gemspec` `podspec` `thor` `irb` | 4121 | × |  | × | × | × |  | × |  | × | × |  | × | × |
| `ruleslanguage` | — | 3804 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `rust` | `rs` | 3008 | × |  | × |  |  |  | × |  | × |  |  | × | × |
| `sas` | — | 4727 | × |  |  |  |  |  | × |  | × |  |  | × | × |
| `scala` | — | 2039 | × |  |  |  |  |  | ● |  | × |  |  | × | × |
| `scheme` | `scm` | 3415 | × |  |  | × |  |  |  |  | × |  | × | × | × |
| `scilab` | `sci` | 1165 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `scss` | — | 14359 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `shell` | `console` `shellsession` | 220 | × |  |  |  |  | × |  |  |  | × |  |  |  |
| `smali` | — | 1065 | × |  |  |  |  |  |  |  | × |  |  |  |  |
| `smalltalk` | `st` | 629 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `sml` | `ml` | 1111 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `sql` | `mysql`∗ `oracle`∗ | 6524 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `stan` | `stanfuncs` | 6160 | × |  |  |  |  |  | × |  |  |  |  |  | × |
| `stata` | `do` `ado` | 16684 | × |  |  |  |  |  |  |  | × |  |  |  | × |
| `step21` | `p21` `step` `stp` | 592 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `stylus` | `styl` | 13649 | × |  |  |  |  |  |  |  |  | × |  | × | × |
| `subunit` | — | 479 |  |  |  |  |  |  |  |  | × |  |  |  |  |
| `swift` | — | 8240 | × |  |  |  |  |  | ● |  | × | × |  | × | × |
| `taggerscript` | — | 404 | × |  |  |  |  |  |  |  |  |  |  |  |  |
| `tap` | — | 369 | × |  |  |  |  | × |  |  | × |  |  |  |  |
| `tcl` | `tk` | 1887 | × |  |  |  |  |  |  |  | × |  | × |  | × |
| `thrift` | — | 648 | × |  |  |  |  |  |  |  |  | × | × | × | × |
| `tp` | — | 1589 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `twig` | `craftcms` | 2399 | × |  |  |  |  | × | ● |  | × |  |  |  | × |
| `typescript` | `ts` `tsx` `mts` `cts` | 8368 | × |  |  | × |  | × | ● |  | × | × |  | × | × |
| `vala` | — | 879 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `vbnet` | `vb` | 2607 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `vbscript` | `vbs` | 1829 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `vbscript-html` | — | 134 |  |  |  |  |  | × |  |  |  |  |  |  |  |
| `verilog` | `v` `sv` `svh` | 5989 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `vhdl` | — | 1966 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| `vim` | — | 8577 | × |  |  |  |  |  | × |  |  |  |  | × | × |
| `wasm` | — | 1676 | × |  |  |  |  |  | × |  |  |  |  | × | × |
| `wren` | — | 2209 | × |  |  |  |  |  | ● |  | × | × |  |  | × |
| `x86asm` | — | 19000 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `xl` | `tao` | 1873 | × |  |  |  |  |  |  |  |  | × | × | × | × |
| `xml` | `html` `xhtml` `rss` `atom` `xjb` `xsd` `xsl` `plist` `wsf` `svg` | 1891 | × |  |  |  |  | × |  |  | × | × | × | × | × |
| `xquery` | `xpath` `xq` `xqm` | 5560 | × |  |  |  |  | × |  |  | × |  |  | × | × |
| `yaml` | `yml` | 2075 | × |  | × |  |  | × |  |  | × |  | × | × | × |
| `zephir` | `zep` | 1547 | × |  |  |  |  |  |  |  | × |  |  | × | × |
| `cedar` | `cedarpolicy` | 382 | × |  |  |  |  |  |  |  |  |  |  | × | × |
| Total | 190 | 560102 | 174 | 5 | 8 | 16 | 9 | 33 | 37 | 0 | 101 | 42 | 28 | 141 | 156 |

## The recorded case

Recording `codeHighlighting` has twelve fences and three Edit steps in each of `dark`, `light`, `dark-ansi`, `custom` and `off`. `customThemeFile` sets `base` to `dark` and overrides `autoAccept`. The `off` variant sets `syntaxHighlightingDisabled`. The table joins `blocks[].language` and `edits[].file` to Names `q5t`, `kVn` and `VXd` using Markdown `Pt` and Edit `de`. None needs the unknown-language fallback.

| Fence or Edit | Grammar | Features | Direct dependencies in VXd |
| --- | --- | --- | --- |
| `rust` | `rust` | A R M V I K | — |
| `typescript` | `typescript` | A O S M V T I K | css, graphql, xml |
| `javascript` | `javascript` | A O S M V T I K | css, graphql, xml |
| `python` | `python` | A M V P I K | — |
| `json` | `json` | A I K | — |
| `bash` | `bash` | A O E M V T K | — |
| `markdown` | `markdown` | A R S V | xml |
| `yaml` | `yaml` | A R S V P I K | ruby |
| `toml` | `ini` | A B V T I | — |
| `html` | `xml` | A S V T P I K | css, handlebars, javascript |
| `css` | `css` | A V P I K | — |
| `go` | `go` | A V I K | — |
| `lib.rs` | `rust` | A R M V I K | — |
| `app.ts` | `typescript` | A O S M V T I K | css, graphql, xml |
| `main.py` | `python` | A M V P I K | — |

The twelve distinct top-level grammars need every marked feature except an `endScope` map. Only `ini` needs the loader's look-behind here. `markdown`, `rust` and `yaml` have back-references. `bash`, `javascript` and `typescript` need begin callbacks. `bash` also needs end callbacks. Registry `ensureLanguage` adds `graphql`, `handlebars` and `ruby` through `VXd`. Names `gol` also loads `cedar` at startup.

Recording `variants[].steps[].rows` and `styles` show the result. In `rust` row 8, `use` has `fg=12` under dark and `fg=4` under light. With highlighting off, the row shows the dim language label. In dark `edit-rs`, row 27 has `bg=#3d0100` and `bg=#5c0200`. Row 28 includes `fg=#75715e,bg=#044700`. These cells do not uniquely identify scopes. Reply `h` gives both `keyword` and `literal` the same colour.

## The colours

### Reply blocks

Reply `h` is the 16-colour map. `s=He.blueBright`. Reply `b` switches to `f` when `v0e` in `chunk-3c7s8m3p.js` finds a theme starting with `light`. `f` replaces every `s` with `He.blue` and keeps every other value. `r` uses `He.reset` or preserves resets around newlines for text already containing `\x1B[0m`.

Reply `m` applies styles from the children out. `d` strips a leading `hljs-` and tries the exact scope, then removes the last dotted component repeatedly. An unmatched scope adds no style. The prefix helper is `sT` in `chunk-wpg1dt0m.js`.

| Scope | h |
| --- | --- |
| `keyword` | `s` |
| `built_in` | `He.cyan` |
| `type` | `He.cyan.dim` |
| `literal` | `s` |
| `number` | `He.green` |
| `regexp` | `He.red` |
| `string` | `He.red` |
| `subst` | `r` |
| `symbol` | `r` |
| `class` | `s` |
| `function` | `He.yellow` |
| `title` | `r` |
| `title.function` | `He.yellow` |
| `title.class` | `s` |
| `params` | `r` |
| `comment` | `He.green` |
| `doctag` | `He.green` |
| `meta` | `He.grey` |
| `meta-keyword` | `r` |
| `meta-string` | `r` |
| `meta.keyword` | `r` |
| `meta.string` | `r` |
| `section` | `r` |
| `tag` | `He.grey` |
| `name` | `s` |
| `attr` | `He.cyan` |
| `attribute` | `r` |
| `variable` | `r` |
| `bullet` | `r` |
| `code` | `r` |
| `emphasis` | `He.italic` |
| `strong` | `He.bold` |
| `link` | `He.underline` |
| `quote` | `r` |
| `addition` | `He.green` |
| `deletion` | `He.red` |

### Edit diffs

Edit `Le` checks `includes("ansi")` first, then `includes("dark")` for `Monokai Extended`. Everything else gives `GitHub`. `ae` selects the corresponding scope map. `ce` uses `truecolor` at `He.level>=3` outside ANSI themes and `color256` below that. For dark additions in `color256`, `Q.buildRows` uses `Re`, which starts with `q` and changes only the listed entries.

Edit `u` denotes red, green and blue with `a:255`. `C` stores a palette index with `a:0`. `_=u(248,248,242)`, `W=u(51,51,51)` and `E={r:0,g:0,b:0,a:1}`. `G` emits default foreground or background for `E` and uses `we` to quantise RGB in `color256`.

| Scope | ansi (Me) | Monokai Extended (q) | GitHub (Z) | Re overrides |
| --- | --- | --- | --- | --- |
| `keyword` | `C(13)` | `u(249,38,114)` | `u(167,29,93)` | `C(218)` |
| `_storage` | `C(14)` | `u(102,217,239)` | `u(167,29,93)` | — |
| `built_in` | `C(14)` | `u(166,226,46)` | `u(0,134,179)` | — |
| `type` | `C(14)` | `u(166,226,46)` | `u(0,134,179)` | — |
| `literal` | `C(12)` | `u(190,132,255)` | `u(0,134,179)` | `C(183)` |
| `number` | `C(12)` | `u(190,132,255)` | `u(0,134,179)` | `C(183)` |
| `string` | `C(10)` | `u(230,219,116)` | `u(24,54,145)` | — |
| `title` | `C(11)` | `u(166,226,46)` | `u(121,93,163)` | — |
| `title.function` | `C(11)` | `u(166,226,46)` | `u(121,93,163)` | — |
| `title.class` | `C(11)` | `u(166,226,46)` | `W` | — |
| `title.class.inherited` | — | `u(166,226,46)` | `W` | — |
| `params` | — | `u(253,151,31)` | `u(0,134,179)` | `C(215)` |
| `comment` | `C(8)` | `u(117,113,94)` | `u(150,152,150)` | `C(250)` |
| `meta` | `C(8)` | `u(117,113,94)` | `u(150,152,150)` | `C(250)` |
| `attr` | — | `u(166,226,46)` | `u(0,134,179)` | — |
| `attribute` | — | `u(166,226,46)` | `u(0,134,179)` | — |
| `variable` | — | `_` | `u(0,134,179)` | — |
| `variable.language` | — | `_` | `u(0,134,179)` | — |
| `property` | — | `_` | `u(0,134,179)` | — |
| `operator` | — | `u(249,38,114)` | `u(167,29,93)` | `C(218)` |
| `punctuation` | — | `_` | `W` | — |
| `symbol` | — | `u(190,132,255)` | `u(0,134,179)` | `C(183)` |
| `regexp` | — | `u(230,219,116)` | `u(24,54,145)` | — |
| `subst` | — | `_` | `W` | — |

A dash means the map has no entry. Edit `fe` inherits the enclosing scope. It changes `keyword` to `_storage` when the trimmed text belongs to `Ee`.

`const`, `let`, `var`, `function`, `class`, `type`, `interface`, `enum`, `namespace`, `module`, `def`, `fn`, `func`, `struct`, `trait`, `impl`

Edit `Ae` tries the full scope and then the part before the first dot (`chunk-wpg1dt0m.js` `Be`). It falls back to the theme foreground. Edit `ae` uses `_` for dark and `W` for light. ANSI uses `C(7)` for dark and `C(0)` otherwise. `ke` can replace `_` or `W` on `E` with the terminal default.

### Line and word backgrounds

Edit `ae` defines these values. `F` and `We` select them by marker. `De` applies valid custom `diffAdded`, `diffRemoved`, `diffAddedWord` and `diffRemovedWord` values. Dimmed rows prefer `diffAddedDimmed` and `diffRemovedDimmed` for the lines.

| Branch in `ae` | `addLine` | `addWord` | `deleteLine` | `deleteWord` |
| --- | --- | --- | --- | --- |
| `ansi` | `E` | `E` | `E` | `E` |
| dark, truecolor | `u(2,40,0)` | `u(4,71,0)` | `u(61,1,0)` | `u(92,2,0)` |
| dark, color256 | `C(22)` | `C(28)` | `u(61,1,0)` | `u(92,2,0)` |
| dark daltonized, truecolor | `u(0,27,41)` | `u(0,48,71)` | `u(61,1,0)` | `u(92,2,0)` |
| dark daltonized, color256 | `C(17)` | `C(24)` | `u(61,1,0)` | `u(92,2,0)` |
| light | `u(220,255,220)` | `u(178,255,178)` | `u(255,220,220)` | `u(255,199,199)` |
| light daltonized | `u(219,237,255)` | `u(179,217,255)` | `u(255,220,220)` | `u(255,199,199)` |

Edit `Q.buildRows` skips word comparison on dimmed diffs. `ve` pairs removals with additions in order. `re` groups letters, numbers and underscores, groups whitespace and splits remaining code points. `Ne` suppresses word bands when the changed length divided by the combined length exceeds `te=0.4`. It can reject early using token counts when the unmatched middle has at least `Oe=32` tokens. `qe` aligns ranges to grapheme boundaries. `Ke` changes only the background.

Removed lines have **no syntax colours**. `Q.buildRows` starts their code with `D(c)`, applies the backgrounds and dims the ANSI removal with `je`. The gutter and marker use `ue`. Recording `dark-ansi`, `edit-rs` row 27 shows `fg=9` followed by `dim,fg=7`.

## What each way to carry it has to do

### Rust engine with grammars as data

The port needs an exporter for the grammar factories and a reader for their mode graphs. The inventory counts the source used to build those graphs. It cannot predict their serialised size.

- Preserve sharing and cycles. Grammars `markdown` mutates `contains` and `rust` uses `"self"`. Engine `R`, `L.stateOf`, `spelledOut` and `Pe` handle inheritance, variants, parent ends and `beforeMatch`. Preserve Registry `je` and `ce` pattern substitutions before compiling. Registry `ce` targets `arduino`, `c`, `cpp`, `csharp`, `css`, `handlebars`, `ini`, `markdown`, `perl`, `python`, `ruby` and `rust`. `oe` visits `begin`, `end`, `match` and `illegal`.
- Preserve rule order and offsets. Engine `Z.expression` and `I.find` try sticky expressions at a UTF-16 position. `I.run` handles ignored matches, zero-width progress and illegal matches. `enter` and `leave` implement skipping, exclusions, returning delimiters, parent termination and `starts`. `L.painted` wraps expression arrays and renumbers back-references. `I.paintGroups` checks that the groups reproduce the text.
- Preserve the scope tree. Engine `L.learn` and `I.paintKeywords` handle `$pattern`, case folding, hidden keyword categories and relevance. `I.flush` resumes a named sublanguage or guesses among alternatives. `De.guess` orders by relevance and `supersetOf`. `C.graft` retains the language scope. Reply `S` and Edit `Ie` pass text fragments through `dAs` in `chunk-598skg2w.js` before rendering. Keeping that step in JavaScript also requires `Intl.Segmenter` for graphemes (`$d` in the same file).

#### Functions that data must refer to

Engine `I.isTurnedDown` passes captures and `J` to the callbacks. `J.data` carries state and `ignoreMatch()` rejects a candidate. A data format needs a way to select the following operations.

| Source and operation | Grammars | Physical lines per function in the bundle |
| --- | --- | --- |
| Engine `Ae`, `SHEBANG` rejects a match after offset zero | `bash`, `groovy`, `hy`, `javascript`, `lisp`, `ruby`, `scheme`, `typescript` | 1 begin |
| Engine `Ne`, `END_SAME_AS_BEGIN` saves capture 1 and rejects a different closing capture | `arduino`, `bash`, `c`, `cpp`, `latex`, `pgsql`, `php`, `r`, `ruby` | 1 begin and 1 end |
| Grammars `gcode`, `function r(_,E)` checks the preceding digit or underscore when away from offset zero | `gcode` | 1 begin shared by 6 sites |
| Grammars `isTrulyOpeningTag` checks the following text and looks for a closing tag through `n` | `javascript`, `typescript` | 1 begin in each factory, plus 1 line each for `n` |
| Grammars `php`, `_beginMatch` saves capture 1 or 2 and compares the end against it | `php` | 1 begin and 1 end |

The inventory counts 16 grammars after overlaps. Only `gcode`, `javascript`, `typescript` and `php` declare their own callbacks. The minified source puts each function on one line. The five local function occurrences occupy 122, 286, 286, 38 and 53 characters in table order, excluding `n`. Those lengths come from `count.cjs` function spans. They do not estimate Rust lines.

#### Regular expression probes

Test both `regex` and `fancy-regex` as candidates. Record compilation and captures separately for each library. Neither has been tested here.

| Source | What to verify |
| --- | --- |
| Grammars `ini`, `t.lookahead(/\s*=\s*[^#\s]/)` | Positive look-ahead must leave the separator unconsumed. Test negative look-ahead with the Rust pattern below. |
| Grammars `rust`, `b?r(#*)"(.\|\n)*?"\1(?!#)` | Match the opening hash count, including zero. Registry `he` changes the middle to `[^]{0,10000}?`. Test multiline strings, a wrong closing count and the repetition boundary. |
| Registry `L`, `ie`, `pe` | Test variable-length negative look-behind such as `(?<![A-Za-z]\w*?)` and the fixed-width `(?<![A-Za-z0-9_-])` in `ini`. A search of the raw factories alone misses these. |
| Grammars `python` and `xml`, Engine `L.flags` and `I.isSecondHalf` | Test `\p{XID_Start}`, `\p{XID_Continue}`, `\p{L}`, supplementary characters, word boundaries and case folding with and without `u`. |
| Engine `Z`, `I.find`, `isEndOf`, `L.painted` and `I.paintKeywords` | Compare sticky `y`, global `g`, multiline `m`, optional `i` and `u`, captures, unmatched groups and offsets. Check a nonzero start against the whole string and against the sliced end check. |

### Embedded script engine

Engine `k`, `ae`, `L`, `Z` and `De` require modern JavaScript. Use a runtime that parses class fields, arrow functions, object spread, template strings, optional chaining, `??=` and BigInt literals such as `15n`. Exercise `Map`, `Set`, `WeakMap`, `WeakSet`, `Uint8Array`, `Reflect.get`, `flatMap` and `replaceAll`. Run the same expression probes. Engine `te` also uses `uy` together. The header gives no JavaScript edition. Use the listed constructs as the compatibility check.

Engine imports only `Os` and Grammars only `ge` from `chunk-ehtd2sr1.js`. Searches for `process.`, `Bun.`, `window.`, `document.`, `console.`, `fetch(` and `require(` found no host calls in the two bodies. `Os` defines exports and `ge` wraps a lazy module factory. The host must supply module initialisation and pass text and scope trees across the boundary. Binding uses `import.meta.require` with Bun paths. Registry imports `path` for `uuo` and uses logging on errors. Isolate those dependencies from the tokenizer. The edit renderer itself imports `path` for `de`.

**Redistribution remains open.** Running the bundled code unchanged would require the Engine, the chosen Grammars factories, Names data including Cedar, the relevant Registry patches and bounds, and the necessary loader glue. The colour maps and caller rules remain necessary on either path. The headers say “(c) Anthropic PBC. All rights reserved.” They point to the Legal Agreements. Keep reference assets outside the repository as [ticket 55](../tickets/55-highlighting-engine.md) requires.

Read the upstream highlight.js licence separately and establish the origin and terms of the engine, grammars, modifications and runtime before shipping. Searches for `@license`, `BSD-3-Clause`, `Ivan Sagalaev` and `Redistribution and use` in Engine, Binding, Registry, Names and Grammars found no highlight.js licence text. Those files do not establish permission to redistribute the bundle or a data export.

## What to measure next

[Ticket 55](../tickets/55-highlighting-engine.md) calls for isolated programs on the same Windows machine, build settings and grammar set. The following pins and procedure define the proposed experiment. No package, timing or match results have been measured.

### Fetch list

| Program | Exact inputs | Source for the pin |
| --- | --- | --- |
| Shared harness and baseline | `serde_json = "=1.0.154"` | `Cargo.toml`, `workspace.dependencies.serde_json` |
| Rust probes | `regex = "=1.13.2"` and `fancy-regex = "=0.19.0"`, each in a separate build | `Cargo.toml`, `workspace.dependencies.regex` and the local Cargo index `.cache/fa/nc/fancy-regex`, `vers` and `yanked` |
| Embedded probe | `cc = "=1.13.0"` as a build dependency for a C++ bridge. Build the standalone V8 library from `deps/v8` in the Node.js `26.14.0` source release with its matching build inputs | `Cargo.lock`, `name = "cc"`. `C:/nvm4w/nodejs/node.exe`, `ProductVersion`. `C:/nvm4w/nodejs/LICENSE`, “V8, located at deps/v8” |

The embedded candidate uses V8 in the process. It needs no Node.js host at run time. Verify that the pinned source builds and links before timing. Include any runtime data and native libraries required by that build. Pin transitive dependencies in the experiment lockfile. If a candidate fails a probe, record the failing pattern, input and result. Do not report a partial grammar set as a full comparison.

### Programs and measurements

1. Write a fixture reader and a reference trace exporter. Read Recording `blocks` and `edits` in order. Use `before`, `old_string` and `new_string` to reproduce the hunks shown in `steps[].rows`. In the isolated reference run, save Engine `U` tree paths, text and UTF-16 start and end offsets before Reply `m` or Edit `fe` merges styles. Save resolved language and plain fallbacks. Keep these traces outside the repository.
2. Write a factory exporter and expression probe. Walk the graphs after Registry `je`, preserving cycles, flags and callback identifiers. Run the expression table on both Rust candidates and the script engine. Compare compile failures, match positions and each capture against the reference. Record any translation or unsupported pattern.
3. Build a common renderer with a plain-text baseline, a Rust reader for the exported graphs and an embedded reader for the same grammar set. Use the same input, scope output format, maps and renderer. Include all 187 built-ins in both packages and preserve lazy loading. Replay the recorded case separately. Log actual registrations, including the dependencies in `VXd`.
4. Write a parent process to time fresh child processes. Use one Windows host, target, release profile, linker and stripping policy. Record the hardware and toolchain. Stage inputs before timing. Rotate the baseline and candidate order over 32 runs per build. Keep the first observation and report minimum, median and maximum. These are cold processes with the operating system file cache left alone.
5. Compare all `variants[].steps`. Align the new reply or Edit region by `rows` and expand `styles` to cells. Compare text, foreground, background and attributes. Include tabs, gutters, removed lines, word bands and the dim label when off. Count scope differences against the trace separately. A matching colour cannot prove a matching scope.

| Number to report for each build | Definition for the ticket 55 comparison |
| --- | --- |
| Package bytes | Sum the staged executable, libraries, grammar data, scripts, runtime data and required notices. Give each component, the total and the difference from the plain baseline. Exclude fixtures, build tools and trace files. |
| Cold start | Time from child launch to the same ready signal before the first request. Include eager initialisation. Report elapsed milliseconds and the difference from baseline. |
| First highlighted block | Send Recording `blocks[0]` (`rust`) immediately at ready. Record ready to first complete styled block and launch to that block in milliseconds. Include lazy loads, compilation, tree conversion and rendering. The baseline emits the same text uncoloured. |
| Scope mismatches | Per step and variant, count missing, extra and changed spans against the reference trace. Match on line and offsets, then compare the full scope path. Report the first difference and totals. Without the trace, mark scope parity unverified. |
| Cell mismatches | Per step and variant, count differing cells once each. Report the first row, column, expected and actual text and style. Record fallback and disabled cases separately. |

The owner or delegated orchestrator decides after the measurements under [ticket 55](../tickets/55-highlighting-engine.md).

### Narrowed by the orchestrator, 2026-12-20

Two parts of the proposal above are settled before anything is measured.

- **The embedded way cannot run the reference's bundle.** Its files are the vendor's and are not redistributed (the headers quoted above, and [ticket 55](../tickets/55-highlighting-engine.md)). Ryuzi may ship upstream highlight.js under that project's own licence, once that licence is read. So the embedded candidate is a small script engine that runs upstream highlight.js, and the Rust candidate reads grammar data exported from upstream highlight.js. The reference's own changes (the pattern replacements of Registry `ce`, the work limits) are behaviour that Ryuzi rebuilds in its own code on either way.
- **V8 is not a candidate.** Building it from the Node.js sources is out of proportion for the highlighter of a terminal program. The embedded candidates are QuickJS through the `rquickjs` crate and the Rust engine `boa_engine`.

The measurement therefore compares, in a project of its own outside the workspace: the plain baseline; upstream highlight.js on each of the two script engines; and for the Rust way, before any engine is written, how many patterns of the upstream grammars `fancy-regex` compiles and matches as the script engine matches them. The numbers are those of the table above. No trace is taken from the reference: parity is judged on the cells of case (f), with the colour maps of this document.
