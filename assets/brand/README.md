# Ryuzi brand assets

The brand assets of Ryuzi live here. They are the mark and wordmark of the earlier Ryuzi product, carried over unchanged.

Use these files as the canonical source.

## Defaults

- `wordmark.svg` - default adaptive Ryuzi wordmark with a rounded mark tile. Uses `prefers-color-scheme` and transparent canvas.
- `mark.svg` - default adaptive standalone mark. Uses `prefers-color-scheme` and transparent canvas.
- `icon-512.png` - fixed app icon export for places that require PNG.
- `favicon.ico` - fixed favicon export.

## Explicit Theme Variants

- `wordmark-light.svg` - black Ryuzi wordmark for light backgrounds.
- `wordmark-dark.svg` - white Ryuzi wordmark for dark backgrounds.
- `mark-light.svg` - black standalone mark for light backgrounds.
- `mark-dark.svg` - white standalone mark for dark backgrounds.
- `wordmark-adaptive.svg` - explicit adaptive Ryuzi wordmark alias.
- `mark-adaptive.svg` - explicit adaptive mark alias.
- `mark-solid.svg` - fixed rounded black tile with white mark for app icons, avatars, package identity, and high-control placements.

## Usage

Use the adaptive files when the surface follows the user's global light or dark theme:

```html
<img src="/assets/brand/wordmark.svg" alt="Ryuzi">
```

For Markdown documentation, prefer explicit light and dark sources. Some renderers do not apply the SVG's internal `prefers-color-scheme` styles when the SVG is loaded through a plain Markdown image.

```html
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="/assets/brand/wordmark-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="/assets/brand/wordmark-light.svg">
  <img src="/assets/brand/wordmark-light.svg" alt="Ryuzi" width="560">
</picture>
```

Use explicit variants when the logo is placed on a custom background that may not match the global theme:

```html
<img src="/assets/brand/wordmark-light.svg" alt="Ryuzi">
<img src="/assets/brand/wordmark-dark.svg" alt="Ryuzi">
```

The terminal shell cannot show an image: its header draws the mark in block characters, three rows of eight cells derived from `mark-dark.svg` (see `LOGO` in `src/adapters/input/tui/view.rs`). In other text, the brand name is `ryuzi`.
