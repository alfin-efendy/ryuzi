# 0095. Scale pictures to the reference's limits with the image crate

- Status: accepted
- Date: 2026-12-24
- Decided by: the orchestrator, by the owner's ruling of 2026-12-20 that the orchestrator approves ADRs (dogfood finding 28, step B)
- Kind: parity (dependency)
- Deviates from reference: yes: one limit of 2000x2000 pixels for every Model, without a Model's token budget; a scaled WebP is lossless; no palette PNG and no JPEG steps at 3.75 MB before the 512,000-byte pass; the encoders' bytes are not the reference's
- Spec: f08-actions-and-tools/R11, f02-terminal-interaction/R43, f11-peer-and-control-protocols/R16
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Dogfood finding 28: a sub-agent read screenshots more than 3000 pixels wide, and the Anthropic API refused its request with a 400 for a picture over the many-image limit. Step A (`e749a8f9`) replaces such a picture with text and sends the request again (f05 R29). It stays: it covers a picture brought in before this change, as an older journal holds, and any picture the codec leaves as it is.

The reference does not send such a picture: it scales every picture a Read, a tool server or a paste brings in to its limits before the picture enters the conversation (chunk-2x0z8mdn.js `sln`). Ryuzi had no image codec. It sent every picture as it was read or pasted (the gaps of f08 R11 and f02 R43).

## Decision

Ryuzi scales pictures as the reference does, with the `image` crate 0.25.10. Only `ryuzi-engine` depends on it, with `default-features = false` and the features `png`, `jpeg`, `gif` and `webp`: the four formats the reference sends (chunk-2x0z8mdn.js `se`). The rules are pure, in `crates/ryuzi-engine/src/domain/image.rs`. The codec is an adapter, `crates/ryuzi-engine/src/adapters/output/picture.rs`, behind the narrowest seam, `Effects::pictures()`, a function pointer as `Effects::patterns()` is. Effects without a codec send every picture as it is.

### Limits and rules

| What | Value | Source |
|---|---|---|
| Largest side | 2000 by 2000 pixels | chunk-70dq0r75.js `bT`, `maxWidth` and `maxHeight`; chunk-h430v4g9.js `bu` gives `bT` to a Model without image limits of its own |
| Bytes before a picture is encoded again ahead of the budget pass (not applied, see Consequences) | 3,932,160 (3.75 MiB) | `bT.targetRawSize` |
| Base64 of a picture the codec cannot decode | 5,242,880 (5 MiB) | `bT.maxBase64Size` |
| Byte budget | 512,000 | chunk-70dq0r75.js `jie` |

- **Scaled size.** A width over 2000 comes down to 2000 and the height with it, `Math.round`; then a height still over 2000 likewise (chunk-2x0z8mdn.js `jJo`). 3200x100 becomes 2000x63 and 3000x1200 becomes 2000x800. The note gives this size.
- **Drawn size.** The codec draws inside that size with both sides divided by the larger of their two ratios and rounded (`resize(..., {fit: "inside", withoutEnlargement: true})` in `sln`), so one side can come out a pixel short. The recorded 2600x2000 PNG went out at 1999x1538 under a note of 2000x1538 (`tests/fixtures/context/read-tool-results-more-print.json`, "PNG larger than 2000 pixels"). Ryuzi draws with Lanczos3, the reference codec's default kernel.
- **Output format.** A scaled JPEG stays a JPEG, a scaled WebP a WebP, and a PNG or a GIF becomes a PNG (chunk-2x0z8mdn.js `ue`). A GIF or an animated WebP gives its first frame. A picture within the limit and within the budget goes as it is.
- **Byte budget.** A result over 512,000 bytes is sent as a JPEG: a picture that is not a JPEG tries quality 90 first, then five halving steps search qualities 1 to 89 (1 to 90 for a JPEG); the last quality that fits wins, failing that the smallest encode (chunk-2x0z8mdn.js `pUa`, called by chunk-apeq4vjx.js `ORa` and chunk-2x0z8mdn.js `qI`). The media type comes from the bytes sent (chunk-649j6vtv.js `fWe`).
- **Note.** Beside a scaled picture the Model is told `[Image: original WxH, displayed at wxh. Multiply coordinates by R to map to original image.]`, R the ratio of the widths to two decimals; with a source, `[Image: source: P, original ...]`, and `[Image: source: P]` alone when nothing was scaled (chunk-2x0z8mdn.js `nLe`; chunk-12m9sbwe.js `Qxt`). A Read's note is a text after its result, as recorded in the fixture above.
- **Pictures the codec cannot decode.** One whose header is unreadable is refused with "Unable to resize image — image processing is unavailable and dimensions could not be read from the file header. Please convert the image to PNG, JPEG, GIF, or WebP." One whose header is within the limit and whose base64 is within 5 MiB goes as it is. Otherwise a damaged picture is refused with "Unable to resize image — its pixels could not be decoded (the file may be damaged, or use an encoding Ryuzi cannot read), and {at WxHpx it is over the 2000x2000px limit | it is over the 5MB API limit (X raw, Y base64)}, so it cannot be sent. Re-save it as a PNG or JPEG and try again.", and any other failure with the reference's two remaining texts (chunk-2x0z8mdn.js `sln`, its `catch`, and `fe`). "Claude Code" becomes "Ryuzi", the one span ADR 0025 as amended by ADR 0079 substitutes in a short functional text. The reference's CMYK and animated-WebP reasons do not occur: this codec decodes both.

### Sources

| Source | Reference | Ryuzi |
|---|---|---|
| Read | chunk-apeq4vjx.js `ORa`: `sln`, then `pUa` over the budget; a refusal fails the Read | `application/tools/run.rs` `run_read`; the note goes after the result (`turn_loop.rs`) |
| A tool server's picture | chunk-bh762e2f.js `$p`: the original saved (`CLe`), `qI`, the note with the saved path | `application/tools/mcp.rs` `mcp_image`; a refusal becomes `[Image could not be processed: ...]` under `[Image source: P]` (`qI`'s `D`, `$p`) |
| Paste | chunk-5kd81x6n.js `EJe`: `sln` when the clipboard is read, which reads no picture on a refusal; `qI` when the prompt is sent | `adapters/output/clipboard.rs`: `read` scales, `image` applies the budget |
| A paste into a question | chunk-7efwbsvy.js `w$t`: `qI` | `clipboard::image`, as above |

Left as they are, in both: a notebook's output pictures (the reference passes them through, chunk-2x0z8mdn.js `Mqi`, and Ryuzi leaves them out of the Read); WebFetch, which brings in no picture block; hook output, which brings in no picture (a PostToolUse hook sees the Read's `type`, now the sent one, and `originalSize`, the original's, as chunk-apeq4vjx.js `a7e` gives them); a resumed Session, whose pictures the reference does not scale again; and a background tool server call, which saves its picture to a file. The reference's prompt image blocks (`O2t`), PDF pages, browser extension and session serving have no counterpart in Ryuzi.

### Build and size

On this shared Windows host, release builds of `ryuzi` with `--locked`:

| Measurement | Before (`d8826065`) | After |
|---|---:|---:|
| `ryuzi.exe` | 36,423,680 bytes | 37,752,320 bytes |

The executable grows by 1,328,640 bytes (3.6%). A clean release build of the crate and the 16 packages it added (`cargo build --release --locked -p image` in an empty target folder, which builds the workspace's features, not the crate's defaults) took 20.10 s. In the release build of `ryuzi` after the change, `image` itself took 21.0 s of a 3 min 04 s build and the 17 new units 71.7 s together, most of it in parallel (`--timings`). The 17 packages the lock file gained are `image` 0.25.10, `png` 0.18.1, `fdeflate` 0.3.7, `miniz_oxide` 0.8.9, `zune-jpeg` 0.5.19, `zune-core` 0.5.6, `gif` 0.14.2, `weezl` 0.1.12, `color_quant` 1.1.0, `image-webp` 0.2.5, `quick-error` 2.0.1, `byteorder-lite` 0.1.0, `bytemuck` 1.25.2, `moxcms` 0.8.2, `pxfm` 0.2.3, `num-traits` 0.2.19 and `autocfg` 1.5.2.

## Options not chosen

- **No scaling, step A alone.** Each picture over 3000 pixels on a side then costs a refused request first, and the Model loses the picture for good. A picture between 2000 and 3000 pixels goes at full size where the reference sends at most 2000, so it costs the Model more and shows it different pixels. A picture over 512,000 bytes goes as it is, and the Model is never told a picture's size before scaling, so coordinates it reads from a picture do not map back.
- **Another crate.** `fast_image_resize` only resizes: Ryuzi would still need the four codecs. Bindings to libvips, the reference codec's library, would give the nearest bytes but need a C library and its build at every build, as `btls-sys` already does. `zune-image` covers fewer encoders. `image` is pure Rust, selects formats by feature and already uses `zune-jpeg` and `image-webp` for decoding.

## Consequences

- Every picture a Read, a tool server or a paste brings in reaches the Provider at no more than 2000 pixels on a side and, when it was over, 512,000 bytes. Step A remains for older journals and for a picture this codec leaves as it is.
- The sizes, formats and notes are the reference's. The bytes are not: the PNG, JPEG and WebP encoders differ from the reference codec's, so a recorded byte count such as 7,769 for 3000x1200 cannot be matched.
- Deviations. The reference also bounds a picture by a Model's own limits and image-token budget (chunk-h430v4g9.js `bu`, from the Model registry in chunk-48dbct1s.js; chunk-2x0z8mdn.js `Wir`, `cxe`). Ryuzi has no per-Model image table and applies `bT` to every Model. For current Claude Models the reference keeps 2000 by 2000 but also at most 4,784 tiles of 28 by 28 pixels, so a picture such as 2000 by more than 1848 pixels goes larger from Ryuzi than from the reference. For older Models whose limit is 1568 pixels and 1,568 tiles, Ryuzi sends up to 2000 pixels. The reference encodes a scaled WebP lossy at its codec's default quality; this crate writes WebP lossless only. Before the budget pass the reference re-encodes a picture over 3.75 MB as a palette PNG or a JPEG at falling qualities, then as one at most 1000 pixels wide; Ryuzi skips those steps, since the budget pass that follows brings any picture within the limit under 512,000 bytes.
- The quality of a scaled JPEG is 80, the first quality the reference names; its codec's own default is not in the source. Not measured.
- A paste keeps the scaled picture, and its stored file is that picture, as the reference keeps the picture `EJe` returns.

## Evidence

- Source, `D:/Documents/repo/reference/claude-code-2.1.337/modules`: chunk-70dq0r75.js `bT`, `jie`; chunk-h430v4g9.js `bu`; chunk-2x0z8mdn.js `jJo`, `ue`, `se`, `fe`, `sln`, `pUa`, `qI`, `nLe`; chunk-apeq4vjx.js `ORa`, `a7e`; chunk-bh762e2f.js `$p`; chunk-5kd81x6n.js `EJe`; chunk-12m9sbwe.js `Qxt`, `Rmt`.
- Recordings: `tests/fixtures/context/read-tool-results-more-print.json` ("PNG larger than 2000 pixels": 2600x2000 sent at 1999x1538 with the note), `tests/fixtures/terminal/image-paste-120x40.json` (`images.big`: 3000x1200 sent as a 2000x800 PNG of 7,769 bytes).
- Tests: `crates/ryuzi-engine/src/domain/image.rs` (`a_side_over_the_limit_is_brought_down_to_it_with_the_other_side`, `a_scaled_picture_is_drawn_inside_its_fitted_size`, `a_scaled_picture_keeps_its_format_but_a_gif_becomes_a_png`, `the_model_is_told_the_source_and_the_size_before_scaling`, `a_picture_over_the_budget_becomes_the_best_jpeg_within_it`, `a_picture_the_codec_cannot_decode_goes_as_it_is_only_within_the_limits`), `crates/ryuzi-engine/src/adapters/output/picture.rs`, `crates/ryuzi-engine/src/adapters/output/clipboard.rs`, `crates/ryuzi-engine/src/application/driver/tests.rs::a_picture_a_sub_agent_reads_reaches_the_provider_scaled_to_the_limit` and `apps/cli/tests/common/mcp.rs::mcp_image_result_over_the_limit_print`.
- The crate's features, looked up with Context7 (`/image-rs/image`) and read in the fetched `image-0.25.10/Cargo.toml` (MIT OR Apache-2.0, Rust 1.88): `png = ["dep:png"]`, `jpeg = ["dep:zune-core", "dep:zune-jpeg"]` with the crate's own encoder, `gif = ["dep:gif", "dep:color_quant"]`, `webp = ["dep:image-webp"]`, whose encoder writes lossless WebP only. The defaults left out are `rayon` and eleven more formats (AVIF, BMP, DDS, EXR, farbfeld, HDR, ICO, PNM, QOI, TGA, TIFF).
