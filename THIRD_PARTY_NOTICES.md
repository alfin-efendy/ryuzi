# Third-party notices

This file lists third-party code included in Ryuzi's executable or adapted into Ryuzi's sources, with its license notice, and third-party behavior that Ryuzi's sources reproduce without using the third party's code.

## Included code

The terminal adapter runs these, unchanged, to highlight code blocks and Edit results ([ADR 0085](docs/adr/0085-run-highlight-js-in-quickjs.md)).

- **highlight.js** 11.11.2 (<https://github.com/highlightjs/highlight.js>), BSD-3-Clause, by Ivan Sagalaev, Josh Goebel and other contributors. The core and 186 grammars of the published package `@highlightjs/cdn-assets` 11.11.2 are in `apps/cli/vendor/highlight.js/` and compiled into the executable as scripts.

```text
BSD 3-Clause License

Copyright (c) 2006, Ivan Sagalaev.
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright notice, this
  list of conditions and the following disclaimer.

* Redistributions in binary form must reproduce the above copyright notice,
  this list of conditions and the following disclaimer in the documentation
  and/or other materials provided with the distribution.

* Neither the name of the copyright holder nor the names of its
  contributors may be used to endorse or promote products derived from
  this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

- **QuickJS** (<https://github.com/quickjs-ng/quickjs>), MIT, by Fabrice Bellard, Charlie Gordon, Ben Noordhuis and Saúl Ibarra Corretgé. This JavaScript engine runs the highlight.js scripts. The `rquickjs-sys` crate compiles the C sources it carries into the executable.

```text
The MIT License (MIT)

Copyright (c) 2017-2026 Fabrice Bellard
Copyright (c) 2017-2024 Charlie Gordon
Copyright (c) 2023-2026 Ben Noordhuis
Copyright (c) 2023-2026 Saúl Ibarra Corretgé

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL
THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```

- **rquickjs** 0.15.0 (<https://github.com/DelSkayn/rquickjs>), MIT, by Mees Delzenne and the Rquickjs contributors. The crates `rquickjs`, `rquickjs-core` and `rquickjs-sys` embed QuickJS. They are Cargo dependencies listed in `Cargo.lock`.

```text
MIT License

Copyright (c) 2020 Mees Delzenne
Copyright (c) 2025 Rquickjs Contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

- **Jiff** 1.1.1 (<https://github.com/BurntSushi/jiff>), Unlicense OR MIT, by Andrew Gallant. The crates `jiff`, `jiff-core` and `jiff-tzdb` 1.0.0 resolve the `timeZone` setting for the transcript clocks ([ADR 0086](docs/adr/0086-resolve-iana-time-zones-with-jiff.md)). They are Cargo dependencies listed in `Cargo.lock`. Ryuzi takes them under the MIT license.

```text
The MIT License (MIT)

Copyright (c) 2015 Andrew Gallant

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```

- **IANA Time Zone Database** 2026f (<https://www.iana.org/time-zones>), public domain. `jiff-tzdb` 1.0.0 compiles its rules into the executable, in the "rearguard" form compiled by `zic`.

## Adapted code

None.

## Behavior matched

- **Fuse.js** (<https://github.com/krisk/Fuse>), Apache License 2.0, by Kiro Risk. `src/domain/fuzzy.rs` ranks the command menu as the comparator's matcher does. That matcher is the comparator's own code, not Fuse.js, but it scores as Fuse.js does: a bitap grade of errors over the pattern's length plus the distance over 100, a floor of 0.001, `Number.EPSILON` for an exact match, a field-length norm of 1 / sqrt(words) rounded to three decimals, and an item score that multiplies each text's grade raised to its weight times its norm. No Fuse.js code is included or adapted, so its license text is not reproduced here.
- **ripgrep** (<https://github.com/BurntSushi/ripgrep>), Unlicense OR MIT, by Andrew Gallant. The Grep and Glob tools (`src/adapters/output/search.rs`, `src/application/tools/search.rs`) search as the comparator's embedded ripgrep 14 does. They use none of ripgrep's program code. They link the libraries ripgrep is built from as Cargo dependencies listed in `Cargo.lock`: `ignore`, `globset` and `walkdir`, with `memchr`, `aho-corasick`, `same-file` and `winapi-util`, under Unlicense OR MIT, and `regex`, `regex-automata` and `regex-syntax`, with `bstr`, the `crossbeam` crates and `log`, under MIT OR Apache-2.0. The result texts follow the comparator's fixtures.
- **htmd** (<https://github.com/letmutex/htmd>), Apache License 2.0. The WebFetch adapter uses this Rust library, inspired by [Turndown](https://github.com/mixmark-io/turndown), to convert HTML into Markdown. The converter is a Cargo dependency listed in `Cargo.lock`.
