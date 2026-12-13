# Third-party notices

This file lists third-party code adapted into Ryuzi's sources, with its license notice, and third-party behavior that Ryuzi's sources reproduce without using the third party's code.

## Adapted code

None.

## Behavior matched

- **Fuse.js** (<https://github.com/krisk/Fuse>), Apache License 2.0, by Kiro Risk. `src/domain/fuzzy.rs` ranks the command menu as the comparator's matcher does. That matcher is the comparator's own code, not Fuse.js, but it scores as Fuse.js does: a bitap grade of errors over the pattern's length plus the distance over 100, a floor of 0.001, `Number.EPSILON` for an exact match, a field-length norm of 1 / sqrt(words) rounded to three decimals, and an item score that multiplies each text's grade raised to its weight times its norm. No Fuse.js code is included or adapted, so its license text is not reproduced here.
- **ripgrep** (<https://github.com/BurntSushi/ripgrep>), Unlicense OR MIT, by Andrew Gallant. The Grep and Glob tools (`src/adapters/output/search.rs`, `src/application/tools/search.rs`) search as the comparator's embedded ripgrep 14 does. They use none of ripgrep's program code. They link the libraries ripgrep is built from as Cargo dependencies listed in `Cargo.lock`: `ignore`, `globset` and `walkdir`, with `memchr`, `aho-corasick`, `same-file` and `winapi-util`, under Unlicense OR MIT, and `regex`, `regex-automata` and `regex-syntax`, with `bstr`, the `crossbeam` crates and `log`, under MIT OR Apache-2.0. The result texts follow the comparator's fixtures.
- **htmd** (<https://github.com/letmutex/htmd>), Apache License 2.0. The WebFetch adapter uses this Rust library, inspired by [Turndown](https://github.com/mixmark-io/turndown), to convert HTML into Markdown. The converter is a Cargo dependency listed in `Cargo.lock`.
