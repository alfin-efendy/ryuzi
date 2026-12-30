# Measuring syntax highlighting for R4

QuickJS ran upstream highlight.js in a smaller executable and took less time than Boa on the shared host. Four releases tied on the recorded foregrounds. The [reference inventory](highlighting-engine.md) distinguishes their grammar sets.

The build record and commands are in `D:/ryuzi-probes/orchestrator/tmp/f02-highlight/measure/results.md`. All `out/` paths below start in that same `measure/` directory. The section numbers follow that record.

## Method and machine

The isolated programs used an AMD Ryzen 7 5700X with 8 cores, 16 logical processors and 34,282,012,672 physical bytes. The host ran Windows 11 Pro 10.0.26300, target `x86_64-pc-windows-msvc`, rustc 1.100.1 (20ddd0171) and LLVM 23.1.5. The probe pinned `rquickjs` 0.15.0, `boa_engine` 0.22.0, `fancy-regex` 0.21.0, `regex` 1.13.2 and `serde_json` 1.0.157. Other workers and the test gate shared the machine throughout.

Sections 3 to 7 use **11.13.0** with 194 canonical languages. Section 8 compares minified releases on QuickJS. The plain program echoed the UTF-8 input. The engines loaded the core and bridge on demand, then registered each requested grammar and its case (f) dependencies once. The bytecode build changed only the QuickJS core. The other builds evaluated source or minified scripts. No engine had file, process or network bindings.

The bridge called `highlight` with `ignoreIllegals` true. It walked `_emitter.rootNode` into unmerged pairs of text and scope path, outermost first, and checked that the text reconstructed the input. Debug mode exposed exceptions.

## 3. Engine agreement

QuickJS and Boa agreed on 10/12 complete reply lists and all Edit line lists. The table gives the first differing leaves, indexed from zero. QuickJS bytecode matched source. Minification preserved each engine’s lists.

| Block | Index | QuickJS | Boa |
|---|---:|---|---|
| bash | 0 | `["#!/bin/bash",["meta"]]` | `["#!/bin/bash",["comment"]]` |
| html | 11 | `[">",["tag"]]` | `[">\n  <",["tag"]]` |

The smoke test highlighted each canonical file stem with a newline, in sorted order in a shared runtime. Boa completed 194/194. QuickJS source and bytecode each completed 193/194. Both registered `lsl` but failed to compile its combined matcher on first use with `Error: too many captures`.

See `out/inputs.json`, `out/batch-*.jsonl`, `out/smoke-*.jsonl`, `out/comparison.txt`, `out/min-check.txt` and `out/verification.txt`.

## 4. Agreement with case (f)

The comparison joined `codeHighlighting` to the steps in `tests/fixtures/terminal/custom-themes-and-highlighting-120x40.json`. It checked text and expanded half-open style ranges. Rows follow the fixture, columns start at zero. Replies start at column 2 after matching the whole row sequence including the bullet. Each Go tab expands to eight spaces.

Edit context and additions came from `before`, `old_string` and `new_string` under the matching Update header. Each line starts at column 9 and goes to the engine with a newline. All code spaces count, including the Rust indentation. The comparison excluded gutters, removals, padding, word bands and backgrounds.

The [colour tables](highlighting-engine.md#the-colours) supplied reply foregrounds by innermost mapped scope, dotted fallback and explicit resets. Edit used Monokai Extended or GitHub, storage keywords and full then first-component lookup. Context used terminal default for the theme base. The probe made no adjustments to fit the fixture.

QuickJS matched 2,258/2,300 reply cells and Boa matched 2,146/2,300. Both matched 374/394 Edit cells. Each first difference gives row, column, text, recorded and computed foregrounds and scope path. See `out/cells-quickjs.json` and `out/cells-boa.json`.

| Theme | Step | Cells | QuickJS differences | Boa differences | First difference |
| --- | --- | --- | --- | --- | --- |
| dark | rust | 120 | 0 | 0 | — |
| dark | typescript | 133 | 0 | 0 | — |
| dark | javascript | 109 | 4 | 4 | 27, 10, space, 12 → default, [] |
| dark | python | 100 | 2 | 2 | 30, 28, "!", default → 1, ["string"] |
| dark | json | 73 | 0 | 0 | — |
| dark | bash | 101 | 7 | 18 | QuickJS 28, 7, "-", default → 6, ["attr"]<br>Boa 25, 2, "#", 8 → 2, ["comment"] |
| dark | markdown | 80 | 0 | 0 | — |
| dark | yaml | 65 | 2 | 2 | 25, 7, space, 6 → default, [] |
| dark | toml | 77 | 1 | 1 | 29, 9, space, 6 → default, [] |
| dark | html | 109 | 3 | 48 | 25, 7, space, 12 → 8, ["tag"] |
| dark | css | 82 | 0 | 0 | — |
| dark | go | 101 | 2 | 2 | 22, 9, space, 12 → default, [] |
| dark | edit-rs | 75 | 6 | 6 | 28, 9, space, #50c850 → #f8f8f2, [] |
| dark | edit-ts | 72 | 3 | 3 | 25, 17, space, #f92672 → default, [] |
| dark | edit-py | 50 | 1 | 1 | 25, 19, space, #f92672 → default, [] |
| light | rust | 120 | 0 | 0 | — |
| light | typescript | 133 | 0 | 0 | — |
| light | javascript | 109 | 4 | 4 | 27, 10, space, 4 → default, [] |
| light | python | 100 | 2 | 2 | 30, 28, "!", default → 1, ["string"] |
| light | json | 73 | 0 | 0 | — |
| light | bash | 101 | 7 | 18 | QuickJS 28, 7, "-", default → 6, ["attr"]<br>Boa 25, 2, "#", 8 → 2, ["comment"] |
| light | markdown | 80 | 0 | 0 | — |
| light | yaml | 65 | 2 | 2 | 25, 7, space, 6 → default, [] |
| light | toml | 77 | 1 | 1 | 29, 9, space, 6 → default, [] |
| light | html | 109 | 3 | 48 | 25, 7, space, 4 → 8, ["tag"] |
| light | css | 82 | 0 | 0 | — |
| light | go | 101 | 2 | 2 | 22, 9, space, 4 → default, [] |
| light | edit-rs | 75 | 6 | 6 | 28, 9, space, #248a3d → #333333, [] |
| light | edit-ts | 72 | 3 | 3 | 25, 17, space, #a71d5d → default, [] |
| light | edit-py | 50 | 1 | 1 | 25, 19, space, #a71d5d → default, [] |

## 5. Time under shared load

Each batch rotated the starting program over 32 fresh processes per executable. The probe kept the first observation and left the OS file cache alone. Values are minimum / median / maximum milliseconds from `out/release-{src,min}-time.jsonl`.

Plain includes launch, file read, captured output and exit. Engine timings exclude launch, input parsing and teardown. Core includes runtime, context, core script and bridge. Calls include lazy loading, compilation, tree traversal, JSON conversion and transfer to Rust. The second Rust call repeats the same block.

Host snapshots in `out/release-{src,min}-host.txt` bracket the batches. They give no per-run averages.

- Source CPU went from 20% to 11%, free memory from 18,379,788 to 18,330,772 KiB. One cargo process ran at each end.
- Minified CPU went from 69% to 8%, free memory from 18,410,840 to 18,636,188 KiB. Two cargo and three rustc processes ran at the start, one cargo at the end.

| Shared load | Binary | Launch to exit | Core | Rust first | Rust again | TypeScript first |
| --- | --- | --- | --- | --- | --- | --- |
| src | hl-plain | 6.387 / 7.499 / 41.784 | — | — | — | — |
| src | hl-quickjs | — | 3.741 / 5.538 / 6.822 | 2.404 / 3.937 / 4.716 | 0.468 / 0.763 / 1.110 | 9.117 / 13.048 / 16.580 |
| src | hl-bytecode | — | 1.932 / 2.667 / 7.859 | 2.411 / 4.046 / 4.956 | 0.465 / 0.793 / 1.078 | 10.332 / 14.442 / 17.149 |
| src | hl-boa | — | 14.647 / 19.293 / 25.254 | 12.108 / 17.821 / 24.040 | 3.041 / 4.729 / 6.411 | 47.846 / 65.750 / 74.344 |
| min | hl-plain | 6.406 / 7.613 / 37.607 | — | — | — | — |
| min | hl-quickjs | — | 3.349 / 4.308 / 5.659 | 2.500 / 3.953 / 4.958 | 0.459 / 0.766 / 0.945 | 9.303 / 15.084 / 17.548 |
| min | hl-bytecode | — | 1.851 / 2.497 / 3.230 | 2.561 / 4.078 / 5.076 | 0.488 / 0.851 / 0.965 | 9.895 / 15.026 / 18.435 |
| min | hl-boa | — | 11.354 / 17.273 / 20.013 | 13.607 / 21.657 / 24.951 | 2.194 / 3.478 / 4.720 | 54.600 / 68.799 / 79.593 |

## 6. Size

Executable bytes and increases over the matching plain program come from `out/release-{src,min}.txt` and `out/size-{src,min}.txt`. The size profile inherited release with opt-level s, LTO, one codegen unit and stripping. Deltas include the host, probe code, runtime and linker layout. They exclude harnesses, fixtures, notices and debug sidecars.

| Package | Binary | Release | Added | Size | Added |
| --- | --- | --- | --- | --- | --- |
| src | hl-plain | 147,968 | 0 | 127,488 | 0 |
| src | hl-quickjs | 3,066,880 | 2,918,912 | 2,672,640 | 2,545,152 |
| src | hl-bytecode | 3,219,968 | 3,072,000 | 2,824,704 | 2,697,216 |
| src | hl-boa | 15,984,128 | 15,836,160 | 9,068,544 | 8,941,056 |
| min | hl-plain | 147,968 | 0 | 127,488 | 0 |
| min | hl-quickjs | 2,533,376 | 2,385,408 | 2,139,136 | 2,011,648 |
| min | hl-bytecode | 2,607,616 | 2,459,648 | 2,212,864 | 2,085,376 |
| min | hl-boa | 15,451,136 | 15,303,168 | 8,535,040 | 8,407,552 |

Script bytes precede linker alignment. The embedded source total includes the wrapper. Each engine also embeds `bridge.js` and `patterns.js` (764 and 1,466 bytes).

| Package | Grammar bytes | Published core | Wrapped core | Embedded upstream source total | Bytecode core | Grammars + bytecode |
|---|---:|---:|---:|---:|---:|---:|
| Source | 1,585,291 | 76,547 | 76,616 | 1,661,907 | 225,437 | 1,810,728 |
| Minified | 1,108,097 | 20,385 | 20,403 | 1,128,500 | 90,466 | 1,198,563 |

## 7. Grammar expressions and callbacks

The QuickJS probe walked each factory result once per shared container per grammar before highlighting. It recorded 1,969 links including 100 cycles. It counted RegExp leaves and string expressions by slot, without combining arrays or adding implicit patterns. The 6,659 occurrences span 2,351 distinct source and effective flag combinations. Both Rust builders received multiline and grammar case settings and used their usual Unicode handling. Counts retain the original identities.

| Library | Raw compiled | Rewritten compiled | Remaining | Distinct raw compiled | Distinct rewritten compiled |
|---|---:|---:|---:|---:|---:|
| fancy-regex | 6,627 | 6,659 | 0 | 2,321 | 2,351 |
| regex | 5,921 | 5,947 | 712 | 2,007 | 2,029 |

Four rewrites affected 447 occurrences. Counts overlap.

| Rule | Occurrences |
|---|---:|
| Expand unescaped JS word shorthand `\w` to `[A-Za-z0-9_]`, inserting just the contents inside a class | 417 |
| Escape a literal opening bracket inside a JS character class | 27 |
| Escape a literal opening brace outside a class when it does not introduce a counted repetition, preserving Unicode property escapes | 10 |
| Replace `[^]` with `[\s\S]` | 4 |

The first diagnostic groups the failures. See `out/patterns.json`, `out/probe.jsonl`, `out/totals.txt` and `out/before-word.jsonl`.

| Library | First reason | Raw | After | Example |
|---|---|---:|---:|---|
| fancy-regex | Invalid character class | 31 | 0 | json `[{}[\],:]` |
| fancy-regex | Error building NFA | 1 | 0 | yaml `[\w*@][\w*@ :()\./-]{0,1023}:(?=[ \t]\|$)` |
| regex | Look-around unsupported | 707 | 707 | css `(?=@)` |
| regex | Backreferences unsupported | 5 | 5 | asciidoc `^(={1,6})[ \t].+?([ \t]\1)?$` |
| regex | Unclosed character class | 20 | 0 | json `[{}[\],:]` |
| regex | Missing expression before repetition | 4 | 0 | gml `{` |
| regex | Unclosed counted repetition | 2 | 0 | gml `\s*{` |

After rewriting, `fancy-regex` compiled all 755 occurrences from the twelve top-level grammars. Each expression ran on each recorded block. QuickJS used `matchAll` and Rust used `captures_from_pos` on the full text, advancing a character after empty matches. The probe compared UTF-16 start and end offsets for group zero and every capture, with null for unmatched groups. The 9,060 comparisons found zero differences.

`out/verification.txt` lists the callback counts. The 21 grammars below contain all 70 function properties, 49 `on:begin` and 21 `on:end`. Counting shared functions once per language gives 63. The remaining 173 grammars had none.

| Grammar | Begin | End | Unique |
| --- | --- | --- | --- |
| arduino | 1 | 1 | 2 |
| bash | 4 | 1 | 5 |
| c | 1 | 1 | 2 |
| cpp | 1 | 1 | 2 |
| gcode | 6 | 0 | 1 |
| groovy | 1 | 0 | 1 |
| hy | 1 | 0 | 1 |
| ini | 2 | 0 | 1 |
| javascript | 2 | 0 | 2 |
| latex | 4 | 4 | 8 |
| lisp | 1 | 0 | 1 |
| markdown | 6 | 2 | 8 |
| mathematica | 1 | 0 | 1 |
| pgsql | 1 | 1 | 2 |
| php | 2 | 2 | 4 |
| r | 6 | 6 | 12 |
| ruby | 2 | 1 | 3 |
| rust | 1 | 1 | 2 |
| scheme | 1 | 0 | 1 |
| typescript | 2 | 0 | 2 |
| yaml | 3 | 0 | 2 |

## 8. Agreement by upstream release

Each `out/versions/<release>/` holds `inputs.json`, `batch-quickjs.jsonl` (scope paths), `cells-quickjs.json` (differences) and `smoke-quickjs.jsonl` (first highlights). The 11.13.0 cells file matches section 4 byte for byte.

Counts are differences across dark and light together. All releases share JavaScript 8, Python 4, YAML 4, TOML 2, HTML 6, Go 4, Edit Rust 12, Edit TypeScript 6 and Edit Python 2. Additional blocks contribute the differences shown alongside them.

| Release | Reply / 2300 | Reply spaces | Edit / 394 | Additional blocks | First highlights passed |
|---|---:|---:|---:|---|---:|
|11.9.0|42|22|20|TypeScript 8, Bash 6|191/192|
|11.10.0|34|22|20|Bash 6|191/192|
|11.11.1|34|22|20|Bash 6|191/192|
|11.11.2|34|22|20|Bash 6|191/192|
|11.12.0|34|22|20|Bash 6|192/193|
|11.13.0|42|22|20|Bash 14|193/194|

Every release registered every language. Only `lsl` failed on first use with “too many captures”. The four middle releases tied at 54 differences with byte-identical batch files and identical cell comparisons. Release 11.9.0 also left TypeScript `name` under `params` without `attr`. Release 11.13.0 also scoped Bash `-n` and `-c` as `attr`.

### Non-space differences for all four tied releases

|Theme|Block|Row|Column|Text|Recorded|Computed|Path|
|---|---|---:|---:|---|---|---|---|
|dark|JavaScript|29|26|!|default|1|string|
|dark|JavaScript|29|27|&#96;|default|1|string|
|dark|Python|30|28|!|default|1|string|
|dark|Python|30|29|"|default|1|string|
|dark|Bash|28|16|"|default|1|string|
|dark|Bash|29|22|"|default|1|string|
|light|JavaScript|29|26|!|default|1|string|
|light|JavaScript|29|27|&#96;|default|1|string|
|light|Python|30|28|!|default|1|string|
|light|Python|30|29|"|default|1|string|
|light|Bash|28|16|"|default|1|string|
|light|Bash|29|22|"|default|1|string|

### Spaces for all four tied releases

Each row occurs in both themes. Paths use / for nesting and [] for unscoped text. In all 42 cases the recorded foreground matches the nearest non-space character to the left, including the + marker. A blanket rule would change matching spaces too, such as the one after YAML `version:`.

|Block|Row, column|Left and path|Space path|Right and path|
|---|---|---|---|---|
|JavaScript|27,10|function keyword|[]|greet title.function|
|JavaScript|29,10|return keyword|[]|&#96;Hello, string|
|Bash|29,8|echo built_in|[]|"Hello, string|
|YAML|25,7|name: attr|[]|demo string|
|YAML|27,10|enabled: attr|[]|true literal|
|TOML|29,9|edition attr|[]|= []|
|HTML|25,7|html tag/name|tag|lang tag/attr|
|HTML|26,9|body tag/name|tag|class tag/attr|
|HTML|28,8|p tag/name|tag|id tag/attr|
|Go|22,9|package keyword|[]|main []|
|Go|27,6|func function/keyword|function|main function/title|
|Edit Rust|28,9–12|+ gutter marker outside grammar|[]|let keyword|
|Edit Rust|28,16|let keyword|[]|total variable|
|Edit Rust|28,27|i32 type|[]|= []|
|Edit TypeScript|25,17|return keyword|[]|a []|
|Edit TypeScript|29,14|const keyword|[]|total attr|
|Edit TypeScript|29,28|number built_in|[]|= []|
|Edit Python|25,19|return keyword|[]|a []|

## What the measurements leave open

The smoke test used one short line per grammar. The block comparisons covered twelve top-level grammars and ASCII only. Individual expressions cannot test combined matchers, ordered modes, callbacks, sticky restarts, relevance or sublanguages. Non-ASCII folding and surrogate pairs remain untested.

The recording supplies cells without a reference scope trace. Foreground agreement cannot prove equal scopes, attributes, backgrounds, word bands or disabled behaviour. The probes used case (f) aliases and dependencies. They lacked the full loader, registry replacements and work limits.

No Rust highlighting engine was built. The measurements leave memory use, worst-case runtime, distribution overhead, in-product performance and idle-host timings open.
