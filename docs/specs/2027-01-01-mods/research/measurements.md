# measurements: size, speed and memory of the engines that could run a mod

> Measured on 2027-01-01 on one Windows PC in release builds, with small programs and not in Ryuzi itself. The spec of mods cites it: [../spec.md](../spec.md).

## Libraries

Growth of the executable against an empty program of 154,624 bytes. `ryuzi.exe` had 42,522,624 bytes on that day.

| Library | Growth | Speed | New crates |
|---|---|---|---|
| Oxc 0.165.1 (parser, semantic, transformer, codegen) | 3,537,920 bytes | the 27 TypeScript files of `code-modernization` (258,718 bytes) in 12 to 13 ms | 55 |
| SWC (`swc_core` 89) | 8,728,064 bytes | the same files in 26 to 28 ms | 49 |
| taffy 0.17.0 (flexbox only) | 158,720 bytes | 50 rows of 3 leaves in 0.36 ms, 500 rows in 4.4 ms | 4 |
| V8 158.1.0 | 44,679,680 bytes | see below | 23 |

The licences that these crates declare are in the list of `deny.toml`. `cargo deny` was not run.

## The two published mods in QuickJS

`rquickjs` 0.15 with a module loader and Oxc. Only `register` ran, with a stand-in for `on`, and no hook was called.

| Mod | Hooks | Time to load | Memory held |
|---|---|---|---|
| `claude-security` | 10 | 17 to 22 ms | 0.79 MB |
| `code-modernization` | 13 | 38 to 45 ms | 0.96 MB |

`code-modernization` calls `toLocaleString('en-US')` twice. QuickJS has no `Intl`, so the host has to group the digits.

## The live map of claude-security

The mod's own drawing code with a made-up scan of 900 files and 12 agents, median for one picture. Two runs gave slightly different figures. These are of the second run.

| Size of the map | QuickJS | V8 without JIT | V8 with JIT |
|---|---|---|---|
| 72 by 18 | 4.5 ms | 2.4 ms | 1.2 ms |
| 90 by 40 | 9.4 ms | 4.9 ms | 2.7 ms |
| 160 by 50 | 19.3 ms | 9.5 ms | 5.7 ms |

In the first run QuickJS took 4.3, 9.1 and 17.2 ms, and its slowest pictures took 6.0, 11.6 and 22.9 ms.

## What happens when a script uses up its memory or never ends

- V8 with a limit of 256 MiB and a callback that ends the script: of nine scripts, five ended cleanly, three ended the whole process, and one went past the limit to 4 GB with typed arrays.
- QuickJS survived the six of these scripts that were repeated with it.
- Both can end an endless loop from outside.
