# spell-peer

A controlled stand-in for the spell checkers `aspell`, `hunspell` and `ispell` in their pipe mode (`-a`), for characterization and offline checks. It is a test tool, never a checker offered to users: it knows a handful of words, not a language.

```sh
cargo build --release --manifest-path tools/spell-peer/Cargo.toml
```

Copy the binary into a folder of its own as `aspell.exe`, `hunspell.exe` or `ispell.exe` and put that folder on `PATH`. The name it is started under picks its banner:

| Name | First line |
| --- | --- |
| `aspell` | `@(#) International Ispell Version 3.1.20 (but really Aspell 0.60.8)` |
| `hunspell` | `@(#) International Ispell Version 3.2.06 (but really Hunspell 1.7.2)` |
| any other | `@(#) International Ispell Version 3.4.05 11 Mar 2022` |

It appends to `<name>.log` beside the binary: `args` and its arguments as a JSON array, then `in` for each line it reads and `out` for each line it writes, each as a JSON string after a tab.

Each line it reads answers as pipe mode does: `!` (terse mode), `%` and an empty line answer nothing; any other line, after a leading `^`, is split on spaces and each word gets one answer line, then an empty line ends the answer. The offset is the word's byte offset in the line after the `^`.

| Word | Answer |
| --- | --- |
| `teh` | `& teh 3 <offset>: the, ten, tea` |
| `wrold` | `& wrold 2 <offset>: world, would` |
| `recieve` | `? recieve 0 <offset>: receive` |
| `qzxv` | `# qzxv <offset>` |
| `works` | `+ WORK` |
| `spellchecker` | `-` |
| any other | `*` |

It answers every word also in terse mode, so that a client's handling of `*`, `+` and `-` can be seen. It exits when its input ends.
