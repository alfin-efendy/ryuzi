# drawing: What can a mod draw in the terminal in 2.1.358, and how is it laid out, placed, updated and given input?

> Research note of 2027-01-01 for [the spec of mods](../spec.md), which answers the questions at its end. `T/docs-358` holds the files that Claude Code 2.1.358 unpacks for its `plugin-authoring` skill, and `T/strings-2.1.358.txt` the strings of its executable. They are the vendor's and are not in this repository. The type file has the SHA-256 `f4267a79ac92217a5bd95d326197233728de96e9080a58e3d17052713aa43ed5`.

D = `T/docs-358/claude-code.d.ts-49630be7.txt`; R = `T/docs-358/reference-ec7a1dc1.md`; C = 2.1.337 code under `reference/claude-code-2.1.337/modules` (2.1.358 may differ).

## Answer
- A mod hooks one event, `ui.render`, per component instance, and returns a plain tree, calls `next(e)`, or rewrites props with `next({...e, props})` (D:14702-14709, D:15084-15136; R:229).
- It builds trees from `$.ui.resolve(e)`. The terminal has 12 elements: Box, Text, Button, Input, Select, Link, Code, Markdown, Progress, Client, Raster, Image; no Svg or Shader (D:5684-5711).
- Layout is Ink-style flexbox in character cells, with absolute boxes and hover styles applied without running a hook (D:1326-1529).
- State lives in `$.state`; a read during drawing subscribes the instance and a later write redraws it. Writes during drawing are refused (D:4939-4979; R:212).
- A redraw happens at most 10/s, 30/s for the shown pane, expanded band and prompt hint; a width change redraws all hooked sites, a height change alone redraws none (D:3238-3240, D:16630-16635; R:209).
- A pane docks beside the transcript in fullscreen from 110 columns, else sits inline above the prompt (D:16383-16385; C `chunk-7efwbsvy.js`, `QK`/`DD`).
- An invalid tree costs only that hook or site; the engine draws its own (R:236).

## Details for the spec

### Places (terminal)
| Place | Replaces / wraps | Size and rules |
|---|---|---|
| Pane (`$.ui.open`) | new framed region; one shown, others tabs | dock or inline or `full`; see Pane sizes (D:16348-16431) |
| AbovePrompt | band above prompt, one row per plugin | `maxRows`, `bodyColumns` = column width − 5; taller scrolls; `[-]` collapses (D:15944-16028) |
| AbovePromptList | order/wrapper of band rows | hide, reorder, wrap (D:16029-16089) |
| BesidePrompt | cell right of prompt | fullscreen only; Box, Text, Client, Image; `maxColumns`, `floatRows`, `floatColumns`; no keys (D:16090-16160) |
| BesidePromptList | cell order | D:16161-16178 |
| Underlay / UnderlayList | layer under the whole interface / order | fullscreen only; Box, Text, Raster, Client; no input; paints blank cells only (D:16513-16588) |
| StatusLine | status line under prompt | rewrite `text` or own Box/Text/Link; `maxRows` ≤ 5; never takes keys (D:15861-15909) |
| PromptHint | hint line under prompt | rewrite `hint`, add `tail`, or tree (D:15814-15860) |
| SessionMode | footer mode labels | D:15799-15813 |
| Placeholder | empty-prompt example | `text` only, no tree (D:15910-15943) |
| Spinner | working line | rewrite `word`/`message`/`suffix` or tree (D:15637-15673) |
| TurnDuration, InfoNotice, Welcome | turn footer, notice under logo, logo | tree or props; Welcome props read-only (D:15674-15798) |
| UserMessage, AssistantMessage | transcript rows | tree or rewritten `text`; stored message unchanged (D:15244-15345) |
| CodeBlock | top-level fenced block | asked at open and close; held source capped at 20,000 chars (D:15346-15387) |
| ToolUse, ToolResult, ToolGroup, ToolProgress | tool rows | tree or props (`isExpanded` unfolds group) (D:15388-15636) |
| CommandOutput | slash command output row | tree, transcript width (D:15563-15605) |
| CommandRow | slash-menu label | one line of Text (D:16246-16275) |
| AgentRow | agent list row | tree, `body`, `isHidden` (D:16179-16245) |
| AskUserQuestion | above the dialog only | engine node once; ≤ 12 rows at 40 columns; no width/height/position, no Markdown (D:15153-15184; R:236) |
| Ask | above permission prompt | Box, Text, Link, Code, Markdown only; takes no key (D:15185-15243) |
| Placed (`$.ui.place`) | new transcript row | not saved (D:16433-16460, D:3467-3478) |
| Named appended row; plugin's own component (`$.ui.render`) | `ui.render {plugin, component}` | R:221, R:271 |
| `$.ui.log` / `toast` / `status` / `notice` | dim transcript line / top-right box (4 s) or bar / pinned line / line at a dialog | 2,000 chars drawn; no tree (D:3220-3407) |

Not terminal: **Backdrop** (desktop, mobile), **ContextMenu** (desktop), placement `widget` and `anchoredEdges` (desktop), `ui.pointer` (desktop, mobile).

### Pane sizes and opening
| Rule | Value | Evidence |
|---|---|---|
| Unasked open placed from | 144 columns; 110 once the person opened that id; else `isPlaced:false` with reason. Asked: any width | D:3412-3418; C `chunk-f2ctjz0k.js` `zwe=110,bNn=144` |
| Dock width | none under 110; default min(45%, 90, w−70); chosen/requested clamped to 24..min(45%, w−60); keys step 4 | C `chunk-7efwbsvy.js` `KK`,`QK`,`c7e=4`; D:11200-11205 |
| Inline height | default rows/3; frame fits tree; `rows` is a request, person's size wins; min 5; max rows/3 in fullscreen, else max(rows/3, rows−11) | C `DD`, `Sfo=5,wfo=8,bfo=3`; D:11192-11199 |
| `full` | whole window while asked; on main screen = tallest inline | D:11223-11238 |
| `id`, `title` | 1-64 of `[A-Za-z0-9_-]`; title ≤ 4,096 | D:11131-11145; R:236 |
| Other open args | `focus`, `closeOnEscape`, `holdToasts`, `backgroundColor`, `columns`, `wait` | D:11129-11272 |
| Lifetime | outlasts `/clear`; close origins `person`, `plugin`, `unload` | D:3440-3448, D:11265 |

### Elements: props that act on the terminal
| Element | Props (one line) |
|---|---|
| Box | `key`, `hover`, `position`, `top/left/right/bottom`, `anchor:'above'`, flex direction/grow/shrink/wrap, align/justify, `gap*`, width/height/min*, margin*, padding*, `borderStyle` (single, double, round, bold, singleDouble, doubleSingle, classic, arrow, dashed, quote), border color/dim, `backgroundColor`, `overflow`, `overflowX:'scroll'` (cut, no sideways scroll), `overflowY:'scroll'` (pane only, one), `display` (D:1330-1529; R:236) |
| Box/Text hover | `scope` (1-64 chars) plus restyle subset; `display:'flex'` reveals (D:1289-1324, D:19863-19882) |
| Text | `color`, `backgroundColor`, `dimColor`, `bold`, `italic`, `underline`, `strikethrough`, `inverse`, `weight` (semibold/bold = bold), `wrap`, `maxLines`, `dir`, `hover`; `size`, `mono`, `tabular` ignored (D:19888-19969) |
| Button | `key`, `label`/children, `hotkey` (1 digit, lowercase letter or punctuation), `action` (keybinding name), `plain`, `dimColor`, `variant`, `role`, `autoFocus`, `hover`, `onPress`; drawn `[ label ]` or `1: label` (D:1599-1727) |
| Input | `key`, `label`, `placeholder`, `value`, `submitLabel` (default `submit`), `rows`, `autoFocus`, `onInput`, `onSubmit` (D:8430-8482) |
| Select | `key`, `label`, `options[{value,label}]` (≥1, unique), `value`, `autoFocus`, `onSelect` (D:16708-16757) |
| Link | `href` (≤ 2,048), `label`; OSC 8, else text plus dim URL (D:8650-8665, D:14914-14921) |
| Code | `source`, `language`, `path`, `startLine`, `format:'diff'`, `wrap` (`wrap`, `truncate-end`) (D:2349-2397) |
| Markdown | `key`, `text`, `dimColor`, `onLinkPress`, `pressableLinks` (≤256) (D:8712-8750) |
| Progress | `label` (required), `value`, `max` (1), `valueText`, `color`; pane spinner when no value (D:13011-13036) |
| Client | `key`, `module` (literal relative path), `props` (≤100,000 chars), `width`, `height`, `flexGrow`, `autoFocus` (D:2164-2218) |
| Raster | `key`, `columns` 1-512, `rows` 1-256, base64 cells [codepoint, fg, bg]; width-1 BMP only (D:14568-14595) |
| Image | `key`, `source` (png/rgba ≤ 2 MiB; file; shm), `columns`, `rows` 1-255, `alt` (required); kitty, Ghostty, iTerm2 ≥3.5 (fullscreen, bytes), else `alt` (D:8245-8397) |
| Svg, Shader | **desktop / mobile / VS Code only** |

Also not terminal: Box `blur` (desktop draws it), `mono` (ignored). Color = theme key or raw; keys at D:20281. Spacing steps in cells, across xs,sm=1 md=2 lg=3 xl=4; down 0,0,1,1,2 (D:19079-19081).

Client module: runs on the draw thread with no `$`; `surface` has `elements` (no Client, Raster, Image, Progress), `state/setState`, `columns/rows`, `every`, `onKey`, `onPointer` (down/move/up/enter/leave, captured), `post` → `ui.message` (one per frame), `isMotionReduced`, `beneath`. Render-loop guard: 3 self-caused renders unmount (D:2062-2328).

### State and redraw
- `$.state.get/set` with versions and `ifVersion`; library `atom`, `derive`, `memberOf`, `read`, `update`; only the owner writes; survives hot reload; `lasts:"transcript"` survives resume (D:4935-4979, D:24226-24268; R:212, R:278).
- `$.ui.invalidate('ui.render')` for non-state changes; faster calls fold (D:3235-3259).
- `$.ui.blit` repaints Raster/keyed Image without a render: 120/s taken, about 60 shown (D:3261-3281).
- Hooks have 30 s total of `$` calls on `ui.render` before skip (R:296). New agent rows wait ≤300 ms (D:16197).

### Focus, keys, mouse
| Topic | Rule | Evidence |
|---|---|---|
| Focus sites | only Pane and band keep a ring | D:22613-22617 |
| Take focus | `ctrl+x tab`, click, or `open({focus})` (granted only with empty composer, no dialog) | D:11146-11153 |
| Pane keys | Tab/Shift+Tab ring, Enter press, Esc leave, arrows/PgUp/PgDn/Home/End scroll, `ctrl+x`+arrows resize, `ctrl+x x` close | C `chunk-z0vtgbmd.js` context `Pane` |
| Band keys | also Left/Right, Space; `ctrl+x ctrl+a` collapse | C same, context `AbovePrompt` |
| Hotkeys | only while site focused (a bare digit in empty composer presses a band button); duplicate: same plugin later wins, two plugins neither | D:1639-1648 |
| Events | `ui.press`, `ui.input` (change, submit), `ui.select`, `ui.focus` and `ui.scroll` (both may be denied/rewritten), `ui.close`, `ui.message` | D:22613-23400 |
| `ui.key` | every prompt/pane/band key, hooked by exact name, may consume or remap; 50 ms; not during dialogs, Ctrl+C/D/Z, bound chords, pastes, full pane | R:361-387, R:241 |
| Plugin-driven | `$.ui.focus`, `$.ui.scroll`, `$.ui.view`, `$.ui.copy`, `$.ui.selection` | D:3499-3575 |
| Mouse | clicks, link presses and selection are reported in fullscreen; `ui.scroll` by wheel | D:8732-8737, D:3545-3553, D:23298-23331 |

`$.keys` does not exist (searched D); bindings are reached only by Button `action` and `ui.key`. `$.theme` has `set`/`clear` only (D:3577-3625): backdrop, sound and style are **desktop/mobile**; `colors` "where it reads one".

### Limits
| Limit | Number | Evidence |
|---|---|---|
| Text drawn per tree | 100,000 chars, then a note; Input values a second 100,000 | R:236 |
| Client tree | 20,000 nodes, 32 deep, 100,000 chars | D:2065-2068 |
| Names (keys, paths, values) | 10,000; Link 2,048 | R:236 |
| Band and underlay | rows/layers share one tree's limits | D:15952, D:16541 |
| Toasts | 50 in stack, 50 waiting | R:236; D:3344 |
| Hidden states | Underlay off under dialog, reduced motion, screen reader; BesidePrompt off with picker, help, collapsed band, screen reader | D:16538, D:16107 |

## Not found
- The node/depth limit numbers for a hook's whole tree (only Client's, D:2065; R says limits exist).
- The 10/30 per second throttle in C: searched `chunk-*.js` by interval/throttle patterns; numbers rest on D.
- Whether the terminal paints `$.theme.set({colors})`: D:3592, D:20384-20396 do not say.
- Main-screen mouse behaviour stated outright; whether the 110/144 floors differ inline. Not tried (would need running).
- Where `DD`'s height cap meets the D:11192 text "up to what the layout spares" was read from minified code only.

## Questions for the user
- Does Ryuzi build `Client` surface modules (a second JS runtime on the draw thread), `Raster`, `Image` and `Underlay`, or only the tree elements?
- Several places are fullscreen-only (BesidePrompt, Underlay, dock). Which of Ryuzi's screens must carry them in the first release?
- For desktop-only items (Svg, Shader, Backdrop, ContextMenu, sound), accept-and-ignore or refuse?
