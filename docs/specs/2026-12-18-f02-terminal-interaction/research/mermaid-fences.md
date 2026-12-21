# How the terminal draws Mermaid fences in replies

[Spike 88](../tickets/88-mermaid-fences.md) for [R82 and D27](../spec.md), 2026-12-21. **The drawing is reachable.** A fresh profile shows source. With one cached switch seeded and disk reads allowed, the same executable draws flowcharts and sequence diagrams. Screen-reader mode keeps source even then. No observation here establishes the rollout for a real installation.

I recommend implementing the enabled behaviour in Rust in the terminal adapter, with the screen-reader exclusion and all the fallbacks below. Choosing that behaviour for every ordinary Session would change the fresh-profile result. The orchestrator must decide this point before implementation. Sections 1 and 2 separate the evidence from that choice.

## 1. What was recorded

[Mermaid fences](../../../../tests/fixtures/terminal/mermaid-fences-120x40.json), evidence `2c7566cc-b394-4b4e-9384-e0fe96ae791c`. Claude Code 2.1.337, pin `22c67de30d21ccd5`. Windows inbox conhost at AS2 under ADRs 0001 and 0083. Windows Terminal remains unverified. Stock case folder `spike-mermaid`, label `m88`, run 1 per case. The fixture groups identical blocks of cells. Select the launch in `expected` and pair its block keys with its named input list in order. The rows include the reply margins. Only the reply region is retained.

`driver/mermaid.py` used a fresh trusted, onboarded profile, mock Provider on loopback, dark theme, true colour, no inherited environment. Both arms kept telemetry and nonessential traffic off and set `CLAUDE_CODE_GB_DISK_CACHE_WHEN_TELEMETRY_OFF=1`. In `seed-*` only, `prepare` added `"cachedFeatureFlags":{"tengu_mermaid_mod":true}` to the profile's own `.claude.json`. No timestamp, second gate, plugin installation or server answer. `default-*` omitted this entry. `full` leaves `tui` unset, `classic` sets it to `default`, `reader` adds `--ax-screen-reader` to the ordinary launch. `-80` resizes conhost from 120×40 to 80×24 before the first prompt. Each case is one prompt, Enter, the listed reply, wait for its last paragraph and snapshot. For every adjacent pair of Turns the next main request contained the previous reply verbatim, including both delimiters.

| Matrix case at both sizes | Default and either reader launch | Seeded fullscreen and classic |
| --- | --- | --- |
| `flow`, `branch` | Original flowchart or graph | Two square boxes, then a four-node split and join with rounded ends, dotted and thick lines and a yes label |
| `sequence`, `exchange` | Original sequenceDiagram | Two participants with ping, then named participants, numbered messages in opposite directions, loop and end rules and a note |
| `unsupported`, `malformed`, `wide` | Original | Pie, dangling arrow and 121 W label all stay source, with ordinary line wrapping and both paragraphs |
| `fit` | Original | 80 Z label draws at 120, stays source at 80 |
| `list` | Item followed by source | Item followed by the drawing at column 2, even with the two-space fence indent |
| `pair` | Both sources | Flowchart, Between, sequence diagram, in order |
| `ordinary` | JavaScript control | Same ordinary renderer |

At 80 the beginning of seeded `exchange` and `pair` scrolled off in both visual modes. The same applies to `self` and `cycle` in `more-classic-80`. Compare just the visible suffix there. `driver/detail.py` adds `more-{full,classic}-{80,120}` with the same seed. `notes` and `twice` fit complete examples on the smaller screen. `self` shows a dotted self return and cross. `group` gives the subgraph text below the boxes. `cycle` puts the return path on the right in BT. `mixed` draws the first fence, retains the unsupported tilde fence with its original capitalisation and leaves the text control alone. `verify` supplies the next request. `compact` needs reduced spacing. `edge` is exactly columns minus two cells and draws. `over` adds one cell and stays source. These are useful checks against subtracting the reply margin twice.

For example, `seed-full-120/flow` has these cells between the paragraphs.

```text
  mermaid · flowchart
  ┌───┐   ┌───┐
  │ A ├──▶│ B │
  └───┘   └───┘
```

The label is dim in [2,21), the sequence label in [2,28), plain `mermaid` in [2,9). The drawing uses default foreground and background, with no token colours. Keep the fixture's actual space attributes. In `seed-classic-120/pair` the second label has separate dim runs with default spaces. The classic `flow` dot is white followed by a space with foreground `#d77757`, fullscreen leaves that space default. `seed-reader-120/flow` has `claude: Before flow`, unstyled label and source at column zero. Substitute Ryuzi's identity when comparing. Do not make a rule that colours all intervening spaces.

| Additional 120×40 fullscreen controls from `driver/controls.py`, input `flow` | Recorded |
| --- | --- |
| `stock` without disk variable or seed, `disk-off` with seed alone | Source in both |
| `plugin-on` without seed, `plugin-off` with seed | Source in both |
| `old-key` with just `cachedGrowthBookFeatures.tengu_mermaid_mod=true` | Drawing |
| `both` with that old map false and new map true | Source |
| `hooks-off` with `tengu_plugin_hooks_modules=false` alongside the seed, `flags-off` with `CLAUDE_CODE_DISABLE_FEATURE_FLAGS=1` | Source in both |

## 2. Activation traced in build 2.1.337

File names below refer to individual modules of the pinned build. Unqualified function names in sections 2–6 belong to `chunk-916hpqcv.js`. A user needs an eligible terminal launch, an available and enabled built-in with its hook running, screen-reader mode off, a truthy Mermaid answer at first lookup and a complete drawable fence that fits. There is no Mermaid enable command or installation step in this path. The only literal switch reader is `ae`. The observed cache is a way to reproduce the answer offline, not evidence that a user has received it.

### Registration and eligibility

1. `chunk-dxmattfg.js` `Vee` initialises once. It offers `cc-plugin-mermaid` unless the entrypoint is `local-agent`, a tenant entrypoint was supplied or the entrypoint starts with `remote` (`chunk-7azygd57.js` `w3n`). `chunk-r1revdv2.js` `aie` respects the bundled allowlist, loads and checks the module and calls `registerPlugin`. `Vt` hands `Ey` the interface plugin, `ae` and `eM`'s hooks module. `Ey` stores it and registers its scan or shipped descriptor where applicable. `ze` declares `ui.render` with no calls.
2. `lie` in `chunk-r1revdv2.js` rejects missing or failed built-ins and calls availability, failing closed on exceptions. `ae` short-circuits in order on `zA()`, `!Vm()` and `Gt("tengu_mermaid_mod",le)`. `le` is false. Separately `xWe` and `Emi` split available plugins into enabled and disabled. There is no `defaultEnabled` on `Vt`, so the ordinary default here is true. `enabledPlugins["cc-plugin-mermaid@builtin"]` can disable it (`Hr` in `chunk-w5hzhzjk.js`, `plugin-off`). Enabling cannot make it available (`plugin-on`). `chunk-apeq4vjx.js` `CDi` merges plugin sources. The recordings concern an ordinary trusted Workspace without competing plugins or policy.
3. `chunk-55dajbje.js` `zA` requires no refusal from `chunk-jwmcmt0q.js` `bw` and a positive `IBn`. `bw` rules out the HTTP tool daemon (`chunk-qwxbhscz.js` `kl`) and diskless tenant (`chunk-1fxgzmkf.js` `K/Ee`). `IBn` reads `GE` = `tengu_plugin_hooks_modules` with `OG` true via `S` in `chunk-48dbct1s.js`. A non-default answer falls back to true for a non-default flag host without tunnelling (`Dy`, `WSs` returns false) or when `p` holds. The latter requires `!Der.isFollowed`, flags enabled, disk or payload source, no held or potential credential (`!Vmi()`), and no listed answer (`!Rnl(GE)`). `qdn/n/l/i` asynchronously check absence, initially conservative and still conservative on error. The harness dummy key makes `i` true. Thus the explicit false in `hooks-off` works. `Ler` and `Xgo` add restrictions elsewhere. They are not the predicate in `ae`. Even though `chunk-apeq4vjx.js` `ICi` can still load built-ins generally, this one checks `zA` itself.
4. `chunk-74vjqhew.js` `Vm` calls the host's memoised `A.isEnabled`. Precedence is `--ax-screen-reader`, then a defined `CLAUDE_AX_SCREEN_READER` value, then the first allowed `axScreenReader` setting being true (`xoe` and `chunk-3j5m6x2e.js` `qt`). A positive request still takes `tengu_ax_screen_reader` through `#l`, default true. The editor marker affects attribution and exposure. The recorded reader launch blocks Mermaid before the lookup.

### Where the answer comes from

In `chunk-48dbct1s.js`, `Gt` stores the first `S` result by key in `wo().pinnedFeatureValues`, including false. `wo` in `chunk-g3xfx4bx.js` selects launch context state. A later refresh cannot replace an existing pin through `Gt`. `S → En → ze → la.getFeatureValueWithSource` is synchronous. It does not wait for a fetch.

- Override slots precede the answer, but `getEnvironmentOverrides` returns null, `readConfigOverrides` returns undefined and `setConfigOverride/clearConfigOverrides` do nothing in this build. Even though `Ww` mentions `CLAUDE_INTERNAL_FC_OVERRIDES`, the reader ignores it. There is no working direct environment or settings override here.
- `fetchedValue` prefers a listed answer then the in-memory remote evaluation. `Ww` provides no listed source here. `holdsAnswer` includes a partial answer. A held answer missing the key falls back instead of consulting older disk data. `Ju` substitutes the default for null. `S` can short-circuit an equivalent default without experiment exposure. With no answer and reads allowed, `readSavedFlags` takes the client's saved copy or `Ww → kXd → _e` global config (empty for `kl` or `chunk-wq4xtgxt.js` `hH`). `chunk-9wgavhgp.js` `RB` picks the entire `cachedGrowthBookFeatures` map when non-null, otherwise `cachedFeatureFlags`. Look up `tengu_mermaid_mod` in that map. No timestamp test on this read. Missing, unreadable or disabled gives false.
- `Ww` permits reading through `xd` or the disabled-client disk exception `OU`. `chunk-71qygjwr.js` `Wq` blocks both on truthy `CLAUDE_CODE_DISABLE_FEATURE_FLAGS` or `DISABLE_GROWTHBOOK`. Normally `Nve/Km` disable the client for traffic or telemetry opt-out, non-first-party or hybrid routing (`zb` with host-managed exception), gateway auth (`chunk-1fxgzmkf.js` `cs`) or custom OAuth URL. `FG` has a remote-only recheck (`chunk-3ttvc3vm.js` `eH`). `OU` needs the disk variable above, opt-out (`chunk-f9r8d987.js` `pk/fbt`) and first-party mode (`chunk-gx03qqms.js` `An`). This permits reading under the harness restrictions. The variable alone supplies no value.
- `chunk-gw03y702.js` `jy/getGlobalClaudeFile/nE/qbn` select global state, normally `~/.claude.json` or `CLAUDE_CONFIG_DIR/.claude.json` as here (legacy `.config.json` may take precedence). This is separate from `settings.json`. In `chunk-48dbct1s.js` `la.createClient` and `refreshFeatures`, successful remote evaluation can update the cache. `processRemoteEvalPayload` takes each feature's value or defaultValue. `payloadAsSaved` omits excluded keys and folds in listed values. `syncRemoteEvalToDisk` through `Ww/Ye/X_/Qi` saves `cachedFeatureFlags` and `cachedFeatureFlagsAt` in milliseconds, experiment metadata and a without-plan stamp where applicable. It mirrors the legacy map and timestamp if either already exists or the new timestamp was missing. It can skip unchanged or stale cached results. `savesWhatItFetched` excludes Slack-tag mode, loss of prior auth, signed-out or limited fetches, pre-trust and non-default hosts, and `Ww` excludes diskless and daemon saves. This write path is traced only. No server was asked for a value.

### Which code runs

The outer default `be` exposes name, description, availability, default flag and plugin registration. Inner `Q` exposes itself, the three limits, `register` (`qt`), `registerHooks` (`Ke`), `renderMermaid` (`xe`) and `withDiagrams` (`Fe`). `qt` invokes `Ke` without reporting. The built-in uses `Kt(Q)`. Its `register` calls `Ke` with once-per-outcome reporting for drawn, kept and threw. See `chunk-apeq4vjx.js` `PU/lRs` for the native module and `chunk-m08kkaxf.js` `eac/fu` for invoking its register function.

`chunk-d6s07s7y.js` `Xn` passes assistant text via `TS`, then `jN` hands the result to `xh`, retaining the original parameter when text agrees. `chunk-jqy333nh.js` `TS/E4i` supply terminal surface and conversation columns when available, `jN/Npe/cTn` dispatch `ui.render`. `Ke` matches terminal `AssistantMessage` text only and calls the continuation with a changed text prop only on difference. This is a presentation change. The next-request checks in section 1 confirm that Conversation History retains the source.

## 3. From Markdown to cells, traced

### Fence recognition and limits

`Ke/jt` first look for a line with zero to three ASCII spaces, a run of at least three backticks or at least three tildes, optional spaces or tabs, `mermaid` in any case and only spaces, tabs or CR after it. Missing or null viewport columns use `Ut` = 80. Zero stays zero. `ye` caches even unchanged results by decimal columns, LF and whole text. Delete on reuse and reinsert at the end unless key plus result exceeds 50,000 UTF-16 units. Evict oldest until at most 32 entries and 250,000 units remain.

`Fe/Wt/vt` scan LF-separated lines, tracking one opener of **any** language at a time. Same indentation and marker bounds as above. A backtick opener cannot have another backtick in the info tail. Trim the tail. Close only with zero to three spaces, same marker character repeated at least the opening count and only space, tab or CR after. No nested search. Only a closed block whose whole trimmed info lowercases to `mermaid` is a candidate. A list marker on the opener itself, four spaces, extra info, an unfinished fence or a shorter closer does not qualify. Preserve both paragraphs and every other line.

Remove the exact opener indent from each body line starting with it, leave other lines alone and join with LF. Call `xe` at **columns − 2 − opener indent length** (`Xt`). No minimum width, clipping, rotation to another direction or word wrapping to make a drawing fit. Failed parses, failed placement, overflows and exceptions leave that whole original fence for Markdown, with no error row. Exceptions report threw via `Kt`. A failure does not undo an earlier success or prevent the next attempt.

`Fe/$t` chooses one more backtick than the longest run anywhere in the drawn rows, minimum three. Emit opener with `mermaid · flowchart` or `mermaid · sequence diagram` immediately after the ticks, each drawing row, then the same ticks alone. Prefix **every** line with the opening indent, even for original tilde fences. `chunk-8ztk2q1k.js` `Pt` tries the whole language then its initial word/dot/plus/hash/hyphen token. A full miss gives a dim full label. Neither name resolves here, so `chunk-jqy333nh.js` `mr` passes plaintext through. With highlighting disabled `Pt` itself emits label and text. See [the grammar inventory](highlighting-engine.md) and the actual styles in section 1.

These are **traced boundary tests**, independent of the recordings. Count JavaScript string length in UTF-16 code units, including internal LF. A supplementary character costs two.

| Limit and construction | Just below | At | Just above |
| --- | --- | --- | --- |
| `xe/Xe` before splitting. Pad the body `graph LR` LF `A` (10 units) with spaces after A | 19,999 draws | 20,000 draws | 20,001 keeps source |
| `xe/je` after layout, including subgraph rows, excluding label and delimiters. Use `sequenceDiagram` LF `participant A as ` then N copies of `a` joined by `<br>`. Header N+2 plus one lifeline row | N=296 gives 299, draws | N=297 gives 300, draws | N=298 gives 301, keeps source |
| `Fe/Ue/qe` projected total rewritten reply. Triple backticks with `mermaid`, LF, `graph LR`, LF, `A`, LF, three ticks. This goes from 25 to 44 units. Prefix P copies of `p` and LF | P=59,954 gives 59,999, draws | P=59,955 gives 60,000, draws | P=59,956 gives 60,001, keeps the original 59,982 |

`Ue` sums each line's length plus one on both sides of a replacement. Start with the entire original length. Reject only **positive** deltas taking the running length above 60,000. Charge each accepted delta immediately. Even above the limit a shrinking or equal replacement is allowed. Test two copies where only the first increase fits, and a padded body whose reduction admits the next increase. `ne` is an additional allocation guard of 400,000 grid cells (`_e/He`), checked before drawing. Height of the terminal itself never limits the row count (`exchange`).

### Statements, labels and width

`$e` trims each LF line. A line beginning `%%` rejects the block unless it is exactly `%%`, which is skipped. Split on semicolons outside double quotes and at zero nesting of brackets, parentheses and braces. A double quote toggles with no escape handling. Count any opening delimiter up and any closing delimiter down to a minimum of zero, resetting on each line. Trim parts and drop empties. `xe` requires `Me` on every statement, tries `Ge` only for the exact header `sequenceDiagram`, then `Ie` if no sequence parsed. Unknown headers, empty diagrams and unconsumed invalid statements fail the block.

`_` trims, removes one pair of outer double quotes, splits case-insensitively on `<br>` including optional whitespace before an optional slash, replaces tab with space, drops other C0 and U+007F–009F controls and trims each line. Keep empty label lines. No implicit wrap. `Y` charges zero for an unchanged one-line identifier. A hidden identifier must consist entirely of Unicode letters, numbers or underscore and measure at most 16 cells. Otherwise its charge is infinite. `te` allows 128 hidden cells per diagram.

`w` sums `fe` grapheme widths. `Ae` fast-paths strings entirely in hex 20–7E, A0–AC, AE–2FF, 2190–22FF or 2500–25FC as one cell per scalar. Otherwise `Me` rejects a statement containing any undefined `ke` value. `fe` uses `Intl.Segmenter` graphemes. The following is a width specification for an independent implementation, in inclusive hexadecimal intervals. Apply `ke` in this order.

- Zero for 0900–0D4F if low seven bits are 0–2, 3A–4D except 3D, 51–57 or 62–63 and category is not Mc. Also zero for `nt` below.
- Undefined for Mn, Me, Cf, Cn or Co and the extra `ot` ranges below, after the zero test.
- Two for `tt` below. Otherwise one. Within `fe` alone an undefined width counts as one.

```text
nt
AD 300-36F 600-605 6DD 70F 8E2 E31 E34-E3A E47-E4E EB1 EB4-EBC EC8-ECD
1AB0-1AFF 1DC0-1DFF 200B-200F 2060-2064 20D0-20FF FE00-FE0F FE20-FE2F
FEFF E0000-E007F E0100-E01EF
ot extras
1160-11FF D7B0-D7FF 2630-2637 268A-268F 302A-302D 3099 309A 31E4 31E5
4DC0-4DFF 16FE4 16FF2-16FF6 187F8-187FF 18CFF 18D09-18DF2 1D300-1D376
1F6D8 1FA89-1FA8F 1FABE 1FAC6-1FACD 1FADC-1FADF 1FAE9-1FAEF
tt
1100-115F 17A4 17D8 231A 231B 2329 232A 23E9-23EC 23F0 23F3 25FD 25FE
2614 2615 261D 2648-2653 267F 2693 26A1 26AA 26AB 26BD 26BE 26C4 26C5
26CE 26D4 26EA 26F2 26F3 26F5 26F9 26FA 26FD 2705 270A-270D 2728 274C
274E 2753-2755 2757 2795-2797 27B0 27BF 2B1B 2B1C 2B50 2B55 2E3A 2E3B
2E80-3029 302E-303E 3041-3096 309B-31E3 31EF-4DBF 4E00-A4C6 A960-A97C
AC00-D7A3 F900-FAFF FE10-FE19 FE30-FE6B FF01-FF60 FFE0-FFE6
16FE0-16FE3 16FF0 16FF1 17000-187F7 18800-18CD5 18D00-18D08 1AFF0-1B2FB
1F004 1F0CF 1F18E 1F191-1F19A 1F200-1F320 1F32D-1F335 1F337-1F37C
1F37E-1F393 1F3A0-1F3CC 1F3CF-1F3D3 1F3E0-1F3F0 1F3F4 1F3F8-1F43E
1F440 1F442-1F4FC 1F4FF-1F53D 1F54B-1F54E 1F550-1F567 1F574 1F575
1F57A 1F590 1F595 1F596 1F5A4 1F5FB-1F64F 1F680-1F6C5 1F6CC 1F6D0-1F6D2
1F6D5-1F6D7 1F6DC-1F6DF 1F6EB 1F6EC 1F6F4-1F6FC 1F7E0-1F7F0 1F90C-1F9FF
1FA70-1FA88 1FA90-1FABD 1FABF-1FAC5 1FACE-1FADB 1FAE0-1FAE8 1FAF0-1FAF8
20000-3FFFD
```

`fe/it/st/Ee/ut` give a cluster two cells for any regional indicator, U+20E3, or an Emoji first scalar in 203C–2BFF or 1F000 and above with a joiner or skin tone modifier. Otherwise if FE0E or FE0F occurs and the cluster does not start with a selector, use two if the first width is two or FE0F is present with first scalar ≥80 hex, else one. Otherwise sum scalar widths. Test Unicode versions against conhost before claiming equivalence.

### Shared canvas

`oe/H/U/Ce/re` maintain per-cell links, strongest style, rounded flag and optional text. Join successive orthogonal neighbours in bounds in both directions. OR links with up=1, down=2, left=4, right=8. `Ce` clears one direction on one cell. Masks 0–15 map in order to space, `│ │ │ ─ ┘ ┐ ┤ ─ └ ┌ ├ ─ ┴ ┬ ┼`. Only masks 3 and 12 take the strongest incident style, thick `┃━` over dotted `┆┄` over solid `│─`. Rounded masks 5, 6, 9, 10 give `╯╮╰╭`. Text wins over links. Right-trim each grid row.

`C` advances by cluster width, writing only whole in-bounds clusters. Mark continuation cells with empty strings. Append zero-width clusters after the starting position to the preceding cell. `z` links the perimeter, fills the interior with explicit spaces, optionally rounds the corners and centres the line block vertically and each line horizontally, flooring both offsets. Unless specified otherwise a box is widest label plus four cells by line count plus two, one inner space each side on the widest line.

## 4. Flowcharts, traced

### Grammar

- `Ie/bt` accept lowercase `graph` or `flowchart` alone or with whitespace and TD, TB, BT, LR or RL. Default TD. TB means TD. Require 1–200 distinct nodes and at most 400 directed pairs. `Ie` totals `Y` on final node labels plus group charges.
- `Mt/Le/kt/J` read one or more nodes separated by `&`, optionally chained to more such sets by edges. Space and tab are skipped between tokens. Insert nodes on first sight. For each adjacent pair of sets expand left-major Cartesian pairs. Duplicate IDs in one set or a repeated ordered edge anywhere fail. Reverse edges and self edges are possible. An ID is a nonempty run of letters, numbers and underscores, tested one UTF-16 unit at a time. Bare IDs display themselves.
- `kt/yt` match an immediately adjacent shape, longest openers first. `((text))`, `([text])`, `[(text)]` and `(text)` give rounded boxes. `[[text]]`, `{{text}}`, `[text]` and `{text}` give square corners. No special diamond or cylinder geometry. Read to the first corresponding closer. For an immediately quoted body find its closing quote first, then the closer, with only whitespace between them. Reject missing delimiters, a raw leading slash or backslash inside the label and `:::`. A later explicit label can replace the ID or repeat the same normalised lines and reset rounding. A conflicting custom label fails. Bare reuse leaves the label alone.
- `St/ie` read solid hyphens or thick equals. At least two of the same character with `>`, at least three without. Exactly two without an immediate head starts inline label text through the next double of that character. Consume the full closing run with the same minimum lengths. Thus `-->`, `---`, `==>`, `===`, `-- go -->` and `== ok ===` work. Extra length does not add ranks. Reject an immediate lowercase x, lowercase o or less-than sign after the initial or final run. This catches circle and cross ends and some unspaced bare targets.
- Dotted `St` starts with `-.`. If the next character is neither dot nor hyphen, take inline text to the next `.-`. Consume any additional dots and at least one hyphen. Apply the same final x/o/less-than exclusion. Examples include `-.->`, `-.-` and `-. wait .->`. For all styles consume an optional immediate `>`, skip spaces and tabs, then optionally take text between pipes if no nonblank inline label exists. A missing second pipe fails. Normalise by `_`, join lines with spaces and trim. No reverse or two-headed syntax.
- `At/Ie/kt` open with literal `subgraph ` and a nonempty trimmed remainder. Use that as title, or split at first bracket after a nonempty prefix when the remainder ends in a closing bracket. Trim the prefix as ID, allow only letters, numbers and underscore. Charge `Y` for that ID (empty for plain title). Join title lines with spaces. Close with exact `end`. No nesting, unmatched ends, unclosed groups, node ID matching a group name (explicit ID or plain title), or node in two groups. Membership includes first use in the group even of an existing node. Empty groups and repeated group names have no separate rejection. `_e` appends one row per group in declaration order, `subgraph One: Top, Done` in `group`. Use final member labels joined internally by spaces, separated by comma and space in first membership order. No surrounding group rectangle. If any such row is too wide, keep source.
- There is no directive pass. A single word such as `style` can be a node. Unconsumed syntax such as `style A fill:red`, local `direction LR`, class, click or styling statements, a dangling edge or a missing target fails the entire fence. `Re` also rejects a target with more than one incoming edge if any incoming label is nonempty, counting loops.

### Placement and routing

The following uses rank for distance along the flow and order for the perpendicular axis. All indices start at zero. `Re` builds the layout, `_e` tries normal then compact spacing, `O/Ft` paint.

1. `Oe` traverses nodes and outgoing edges in insertion order, marking self edges and edges to the active DFS stack as loops. `ht` ignores these and queues zero-indegree nodes in order. Set each successor rank to the largest predecessor rank plus one and enqueue when its last incoming edge is processed. Reject a sum over 1,000 of rank distances, charging each loop two (`ft`).
2. In TD/BT, breadth is box width, depth is height. In LR/RL swap these. Slot equals breadth, increased in vertical layouts to at least incoming label width plus two if labelled. For each forward edge create one segment per crossed gap, inserting a breadth-one, slot-one crossing node at each intermediate rank. Only the last segment carries the label and possible head. Preserve style throughout. Rank lists start in node insertion order with crossings appended in edge order.
3. `De/Re` do four stable ordering sweeps, forward, backward, forward, backward. Start beyond the boundary rank each time. Sort each rank by mean index of neighbours in the already visited adjacent rank, using current index for no neighbours. Use predecessors going forward and successors going back. Initialise centres left to right with floor(first slot/2), then add `pe` = ceil((previous slot + current slot)/2) + spacing. Vertical spacing is 3 or compact 1. Horizontal spacing is 1 or compact 0.
4. `gt` does four more sweeps in that order, targeting the mean **centre** of those neighbours or own centre if absent. Round each target to nearest, ties toward positive infinity. Pack from the left taking the maximum of target and preceding packed centre plus `pe`. Independently pack from the right taking the minimum of target and following packed centre minus `pe`. Set centres to floor of the average of the two passes. Subtract the global minimum of centre minus floor(slot/2). Order extent I is the maximum of that normalised left edge plus slot.
5. `Re` stably sorts loops by increasing source rank minus target rank. Give each a channel at I+1, then increase I by two. Add a loop-out segment after the source rank and a loop-in segment before the target, label and possible head on entry. These extra gaps can precede rank zero or follow the last rank.
6. For each gap `xt` permits at most 64 segments including straight ones (`pt`). Straight means same centre, track −1. Among the rest, group by destination if the source has only one nonstraight exit in the gap, otherwise by source, keeping the two key types distinct. At most 24 groups (`mt`). Stable sort groups by first segment's source centre. Repeatedly remove the first eligible group and assign its segments the next track starting at zero. A group waits if a segment in another group starts at the same centre where one of its segments ends, except when that other segment is loop-in or its own is loop-out. No eligible group means failure.
7. `Re` walks gaps from −1 through last rank. Cursor T starts at zero. Before each gap place its preceding rank (none for −1) at T with depth equal to the maximum node depth, at least one. Crossings occupy that whole depth. Centre smaller boxes within it with floor offset. Advance T by rank depth. Skip an empty outside gap. For a gap with A tracks and maximum label width B set stride K to 1 vertical or 2 horizontal. Label size N is zero for B=0, otherwise 1 vertical or B+2 horizontal. Gap start P is T except T−1 for gap −1. Label start V = P+1+A×K. Next T is V for the trailing outside gap, otherwise V+N+K. Final T is rank extent.
8. `_e/Re` use width I and height T vertically, width T and height I horizontally. An early vertical I over budget or horizontal T over budget during gap processing signals too wide. Retry compact on this or final width/area excess. A structural failure ends both attempts. Require final width within budget and width × height ≤400,000. `O` reflects rank coordinate r to T−1−r for BT or RL, then maps to (order,r) vertically or (r,order) horizontally. Text stays upright.
9. `Ft` draws boxes at centre minus floor(breadth/2) and straight links across crossing nodes. A normal route starts at the last depth cell of the source at its centre, runs along rank to P+1+track×K, across to the target centre, then along rank to the target start, one short for a head. Straight segments run directly to that endpoint. Loop-out omits the final leg, loop-in starts at the channel on its track. Connect the two track positions along their channel. Use `U` for each path. At V write a vertical layout's label at target centre minus floor(label width/2). Horizontally write one space either side, starting at the smaller mapped x of the label band plus floor((N−label width−2)/2), on the target centre row. Last paint the heads `▼▲▶◀` toward the target and remove the target's link back to the head (`Ce`).

## 5. Sequence diagrams, traced

### Grammar

`Ge/Bt` process statements in order. Require at least one participant, at most 50 (`Tt`), at most 400 steps (`Pt`), hidden cost at most 128 after each statement and final depth zero. Frames including branches and end, notes and messages count as steps. A declaration alone can draw. Match case exactly except for notes.

- `Ot/We/ue` accept `participant` or `actor` then whitespace and a nonblank remainder. Split on the first literal ` as `. Trim the ID, normalise the alias or full remainder with `_`, charge `Y`, reject an already known ID even if implicit. `ue` also creates implicit participants from notes and messages in first-appearance order. Reject empty IDs or IDs containing less-than, greater-than or colon. Spaces and punctuation can otherwise be part of an ID. Both declaration types use the same box.
- `Bt/Nt` accept `activate` or `deactivate` plus an already known ID. They add no step or activation bar. Exact `autonumber` anywhere numbers **all** messages from 1 after parsing, prefixing only the first text line with the number, dot and space.
- `Bt/ve/Lt` open a frame for `loop alt opt par critical break` as first word or whole line. `else and option` need positive depth and do not change it. No type matching. Exact `end` decreases depth and fails below zero. Each becomes a rule labelled with the whole statement normalised and joined with spaces. No other structural keywords.
- `Bt/_t` accept case-insensitive `note over`, `note left of` or `note right of`, whitespace and a nonblank ID list up to the first colon. Split on commas. Over accepts one or two, sides exactly one. Resolve with `ue`, use minimum and maximum indices, normalise text after the colon with `_`.
- `Ht/Rt` require a colon. Scan hyphens in its prefix from left to right. At each try in order `-->>`, `->>`, `--x`, `--)`, `-->`, `-x`, `-)`, `->`. First match wins. Double hyphen gives dotted, single solid. Endings `>>`, `x`, `)` and `>` mean filled arrow, cross, async and open line respectively. Resolve the entire prefix before the match as sender. Trim receiver and strip one leading plus or minus before `ue`. No activation effect. Normalise the rest after the first colon including further colons. Empty message text still gives one line.
- A statement missing these forms fails the block. There is no generic skip for comments, `rect`, `box`, create/destroy, links, configuration or unknown arrows. Apply the literal matcher before judging. For example `A<<->>B: hi` fails the ID test, while a word before A in a message can become part of the sender ID. A miss produces source, never an error row.

### Geometry

`se` picks the widest line. In `Dt` let d be that width for a step's text and b each participant's widest label plus four. Start left room at floor(first b/2), right room at ceil(last b/2), and each gap at ceil(left b/2)+ceil(right b/2)+2. Work through steps in order.

| Step | `Dt/X/Be` constraint |
| --- | --- |
| Frame | Minimum canvas width is widest frame label plus six |
| Self message | Reserve max(d+2,5) on the right |
| Other message | Span between centres at least d+4 |
| Left or right note | Reserve d+5 left or d+6 right |
| Over one | Reserve ceil((d+4)/2)+1 on both sides |
| Over two distinct participants | Span at least d, reserve two outside each end |

`X` takes the maximum of the current outside room and the reservation, or of the adjacent interior gap and reservation **plus one**. `Be` adds the entire missing span to the last gap before the right participant. Centres start at left room then accumulate gaps. Width is max(frame minimum, last centre + right room + 1). `he` makes note boxes d+4 wide by lines+2 high. Over two, widen to at least centre difference + 5. Left note starts at centre−1−width, right at centre+2, over at floor(mean of centres)−floor(width/2). Shift all centres right to clear any negative note x. Increase width by the shift and extend through all shifted right edges.

`He/Pe` make the common header height H = maximum participant label line count + 2. Start steps at H+1. Add 2 rows per frame, lines+3 per note or self message, lines+2 per other message. Reject width over budget or rectangular area above 400,000. No compact retry. Draw square headers with `z` at centre−floor(b/2), row zero, height H. Connect each bottom middle to the next row. Write `│` on the centre from H to the last row except inside any note rectangle, including its border. No footer boxes.

`Ct/Te` paint over the lifelines in step order. A frame is `── `, label, space and enough `─` to fill the width. A note is a square `z` box at the step start. Centre non-self text between lifelines, starting one after the left centre plus floor((interior width−line width)/2). The row after text has `├` or `┤` at the sender, `─` or `┄` across the interior and a head immediately before the receiver. Heads are `▶◀`, `x`, `><` or the same stroke for open. For self messages write text at centre+2, then run right four cells (`me`), down one, back to centre+1 with `U`. Overwrite the start with `├` and the end with the left-facing head. The spare row after each step shows lifelines.

## 6. Size and implementation choices

### Measured inventory

Byte offsets from the starts of declarations in `chunk-916hpqcv.js`, end excluded. This accounts for all 34,606 bytes of the shipped file, without attributing transitive bundle code to drawing.

| Bytes [start,end) | Count | Responsibility |
| --- | ---: | --- |
| 0–190 | 190 | Header |
| 190–8903 | 8,713 | Imports |
| 8903–9622 | 719 | `ze/be/Q/le/ae`, descriptor, exports and gate |
| 9622–9828 | 206 | `ye` cache |
| 9828–13151 | 3,323 | `tt` through `ke`, widths and labels |
| 13151–15361 | 2,210 | `j` through `re`, shared canvas |
| 15361–20934 | 5,573 | Flow layout `Re/Oe/ht/De/pe/gt/xt` and fit `_e` (412 of these bytes) |
| 20934–22628 | 1,694 | Flow paint `Ft/O` |
| 22628–26197 | 3,569 | Flow parse `bt/Ie` through `J` |
| 26197–26835 | 638 | Sequence fit, allocation, header and lifelines `me/He` |
| 26835–27745 | 910 | Sequence step drawing `Ct/Te` |
| 27745–29509 | 1,764 | Sequence dimensions and placement `Pe/se/he/Dt/X/Be` |
| 29509–31806 | 2,297 | Sequence parse `Rt/Ge/Bt/Ht/ue` |
| 31806–32213 | 407 | Shared statement splitting `$e` |
| 32213–32517 | 304 | Dispatch and limits `Xe/je/xe` |
| 32517–33609 | 1,092 | Fence rewrite `Wt/Fe/Ue` |
| 33609–34606 | 997 | Hook, reporting, registration and exports `jt/Ke/qt/Kt/Vt` |

The flow-specific part is 10,836 bytes, the sequence part 5,609. Six named imports supply `Gt` (`chunk-48dbct1s.js`), `c/a` reporting (`chunk-j4z0g6mt.js`), `Vm` (`chunk-74vjqhew.js`), `eM/Ey` (`chunk-r1revdv2.js`), `zA` (`chunk-55dajbje.js`) and `ge/Os` module helpers (`chunk-ehtd2sr1.js`). Another 216 imports bind no names. From `xe` down the algorithms use local code, ordinary JS collections, typed arrays, Unicode regular expressions and `Intl.Segmenter`. No external diagram engine, browser, font measurement or subprocess is called.

### Estimates and comparison, no build or package fetch

Use an independent Rust implementation under the terminal input adapter. Keep the rewrite on reply display text, before Markdown and after the conversation width is known. Use checked sizes, bounded allocation and the existing plaintext path on decline. Avoid mutating the Session or introducing a Provider port. Count UTF-16 separately from cells. `apps/cli/Cargo.toml` and `Cargo.lock` already supply `regex` 1.13.2 for Unicode classes, `unicode-segmentation` 1.13.3, `unicode-width` 0.2.0 and Ratatui 0.29.0. Use the explicit width exceptions above and test the grapheme and property versions. A generic string width call alone does not implement `Me`. No new production dependency expected.

| Independently written production Rust | Estimated lines |
| --- | ---: |
| Scan, limits, cache and terminal integration | 200–320 |
| Statement and label handling, Unicode and grid | 350–550 |
| Flow grammar | 300–450 |
| Rank, layout, routing and flow drawing | 550–850 |
| Sequence grammar | 180–280 |
| Sequence layout and drawing | 250–400 |
| Total excluding tests | 1,830–2,850 |

These estimates count one small module per responsibility, typed records and error handling. Allow another 900–1,500 lines for fixture comparison and focused tests. No claim about executable growth or elapsed time follows from minified bytes.

For a layered graph library candidate consider **Dagre 0.8.5** (MIT, graphlib 2.1.8 and lodash 4.17.21 as proposed pins, graphlib also uses lodash, both MIT). This is a design comparison. Package metadata, notices and the exact dependency resolution would need verification against an upstream distribution before adoption. None was fetched or run in this offline spike.

| Recording | Direct Rust | Adapting Dagre |
| --- | --- | --- |
| `flow`, `edge`, `over`, `compact` | Use integer slots and the two fit attempts | Supply measured rectangles, translate centre coordinates and replace default spacing and fit. Even one cell changes the result |
| `branch`, `group`, `cycle` | Four passes each for order and centres, DFS return channel and track checks | Replace cycle removal, rank and order selection, positioning and edge points to guarantee the same track and rejection rules. Render group summaries separately |
| `sequence`, `exchange`, `self`, `notes` | One-dimensional constraints and ordered steps | No layered graph placement needed. Same custom code |
| `unsupported`, `malformed`, `wide`, `mixed`, `pair`, `list` | One scanner, two small parsers, one canvas | Still need every syntax and refusal check, glyph and rewrite rule |

Even keeping just graph storage and traversal would leave most of the 550–850 lines for flow placement, plus an estimated 150–300 lines of conversion and runtime handling and three packages. I expect direct Rust to be smaller. Verify against the same cells if the orchestrator wants a trial.

ADR 0085 permits the embedded QuickJS highlighter. Technically an independently authored script or a redistributable upstream package could use a similarly bounded runtime. That decision covers highlight.js specifically. It grants no rights to the comparator bundle. Ship none of its code, descriptors or extracted assets. There is no upstream renderer identified by these imports to load unchanged. A script would still need the exact parsers, fit and painting, a grapheme solution (do not assume `Intl.Segmenter` in QuickJS), limits and data conversion. Pass source as a value, expose no host I/O and preserve the plain fallback. Record a separate runtime and licence decision if extending ADR 0085. No such change is needed for Rust.

## 7. Ruling requested

D27 authorises planning. The seeded run makes this observable by a script. Product-parity/D23 and D46 therefore do **not** justify withdrawal as permanently disabled. The internal switch service itself need not be copied. ADR 0001 measures the resulting terminal cells. ADR 0003 covers identity substitution in help, with no Mermaid option to rename here. ADR 0004 keeps all state and environment names Ryuzi's own. Never read another application's profile, cache or variables. Leave the existing Ryuzi screen-reader path authoritative.

| Ruling | What a new Session shows | Decision required |
| --- | --- | --- |
| Bind to the enabled reference behaviour, my recommendation | Draw where `seed-*` drew, keep reader and refusal cases. This differs from `default-*` for drawable inputs | Follow D27 with an explicit choice of parity condition and record the default difference under ADR 0001. No new command, setting or switch service |
| Local opt-in, default off | Reproduce `default-*` by default and `seed-*` on request | If both states must be selectable, propose one `RYUZI_MERMAID` boolean, or one `mermaidDiagrams` user setting in `~/.ryuzi/settings.json`, never both. ADR 0004 governs naming only. This adds a control with no direct counterpart. Record that deviation under ADR 0001, update the relevant surface inventory and D27. ADR 0003 supplies no new help row |
| Never draw | Matches fresh default and reader. Misses observable seeded output and the owner's request | Would require revisiting D27 and R82 and accepting an explicit parity gap. D23/D46 do not apply |

The first choice satisfies the request for drawings without inventing controls. An owner who requires the unseeded default as well should choose the second. Neither is a claim about how frequently the switch was on. After review record the ruling in the family decision log and any required ADR, with the two recorded conditions and the default discrepancy. No decision, ticket or ledger was changed by this spike.

## 8. Proposed rows and build order

Retain R82 and refine its text after the ruling. The following numbers are provisional. Give each row the fixture in section 1 as evidence and scope `in`.

| Row | Requirement |
| --- | --- |
| R82 | When enabled, the terminal draws supported Mermaid fences in replies in fullscreen and classic. Screen-reader mode keeps the original source. The next Turn sends the original reply to the Provider. |
| R83 | An unsupported, malformed, unfinished or over-limit Mermaid fence stays in the ordinary reply renderer with the surrounding paragraphs and other fences in order. |
| R84 | A supported flowchart shows its labelled boxes, edge styles, arrows, return paths and subgraph summaries in the recorded order and spacing. |
| R85 | A supported sequence diagram shows its participants, lifelines, messages, notes, numbering and frame rules in the recorded order and spacing. |
| R86 | The terminal fits each drawing to the conversation columns less the reply margin and fence indent, shows its dim kind label and keeps source when the drawing does not fit. |

For the recommended ruling replace “When enabled” with “Outside screen-reader mode” in R82. For opt-in specify the selected control and default instead. Leave proof of both reference states. Move the [ledger](../ledger.md) from `unmeasured` to `measured` with fixture proof and an implementation gap after acceptance. If fixture admission awaits a reader, cite the retained evidence and land the fixture with the reader. Name the responsible tickets per row. Mark partial as each behaviour lands and close only on AS2 proof. Regenerate the index and run docs-check on each landing.

**Every ticket below** keeps `terminal_theme`, `terminal_screen_reader`, `terminal_tool_rows` and `terminal_walkthrough` green. Use `terminal_theme` for AS2 replay with `tools/conpty-capture` and the mock Provider under ADR 0083. Compare the aligned reply cells, including foreground, background, attributes, adjacent paragraphs and wrapping at both sizes. Submit with Enter, wait for the last paragraph, check the next request and the unchanged composer. Compare reader mode separately. Test only visible rows of clipped snapshots. Test the chosen default explicitly. Keep the other arm as reference evidence, with a test-only gate at the rewrite boundary if needed. These are future checks, not results of this spike.

| Order and size | Depends on | Outcome and checks beyond the four targets | Rows |
| --- | --- | --- | --- |
| 89 S | 88 ruling | Replay fallback before adding drawing. Assert `unsupported`, `malformed`, `wide`, `ordinary` and `stock`, both reader arms and next-request text | R82, R83 |
| 90 M | 89 | Scan and re-fence on the display path with the ruled gate, common width and canvas helpers. Unit-test `list`, `mixed`, `pair` with controlled drawing results, marker collisions, incomplete blocks, all three boundary triples and missing viewport. Keep undecoded kinds as source | R82, R83, R86 |
| 91 M | 90 | Draw sequence participants and inter-participant messages. Compare `sequence` and the sequence portion of `pair`. Reject unimplemented steps intact. Test message kinds, unknown activations, widths and participant cap | R85, R83, R86 |
| 92 M | 91 | Complete self messages, notes, frame depth, numbering and aliases. Compare `exchange`, `notes` and `self`. Test hidden cells, unbalanced frames and step cap | R85, R83 |
| 93 M | 90 | Draw simple flow paths with shapes, chains, direction and labels. Compare `flow`, `list`, `twice`, `fit`, `edge` and `over`. Unit-test every opener, direction, edge form, fan-out parsing and node and edge caps. Keep layouts still unsupported intact | R84, R83, R86 |
| 94 M | 93 | Complete crossing nodes, rank sweeps, tracks, joins and compact retry. Compare `branch` and `compact`. Test duplicate links, labelled joins, track conflicts, 64 segments, 24 groups and 1,000 spans with one-past failures | R84, R86 |
| 95 M | 94 | Route return channels and append subgraph summaries. Compare `cycle` and `group`. Check self loops, nested groups, conflicting membership and too-wide summaries | R84, R83, R86 |
| 96 S | 92, 95 | Replay the full matrix, `pair`, `mixed` and `verify`, recheck fallback with both parsers live and compare resize, source preservation, labels and reader exclusions. Close only proved gaps | R82–R86 |

[Draft 89](../tickets/89-mermaid-fallback.md) keeps its demo, S size, dependency on 88, ordinary Markdown, follow-up request, AS2 targets and ledger work. Replace AC1's collection task with fixture replay, adding both widths. Preserve AC2 and AC3. In AC4 prove the baseline only and leave the active-decline proof to 96. Drop the open activation question after the ruling. Share the fixture reader with later tickets. Do not build layout in 89.

No recorded outcome required reversing a traced parse or fit rule. Preserve the classic spaces in `pair` and the actual list indentation in `list` as regression tests. If a trace and cells differ later, follow the cells and refer the discrepancy to the orchestrator. Release timing of a remote answer, live rollout, Unicode-version differences, streaming redraws and Windows Terminal remain unmeasured.
