# highlight.js 11.11.2, as published

Ryuzi's terminal adapter highlights code with these scripts, unchanged ([ADR 0085](../../../../docs/adr/0085-run-highlight-js-in-quickjs.md)).

- Package: `@highlightjs/cdn-assets` 11.11.2
- Package integrity: `sha512-0EbO6W7VFmYujj6XIqW0Lp3Hngkm6KSJufX4M+sN8qmuqGayWtLo3TY7yJxR23FLzDSBeTgWHIN0rHD49BUF+w==`
- License: BSD-3-Clause, in `LICENSE` and in the repository's `THIRD_PARTY_NOTICES.md`

The files come from the package's archive, byte for byte:

- `LICENSE`
- `es/core.min.js`
- `es/languages/*.min.js`: 186 of the package's 192 grammars. ADR 0085 leaves out `1c`, `gml`, `isbl`, `mathematica`, `maxima` and `sqf`, which the reference does not carry.

This README and `.gitattributes` are Ryuzi's own. `.gitattributes` keeps git from changing the line ends of the files. Ryuzi's wrapper is outside this folder, in `apps/cli/src/adapters/input/tui/highlight/bridge.js`. No file of the reference is here.

To check a change of these files, compare the archive's SHA-512 in base64 with the integrity above. Then compare the files with the archive's `package/` folder byte for byte, and its `es/languages/` list with the list above.
