# clipboard-stand-in

A stand-in for `powershell.exe` that answers the two clipboard commands of the image paste key (`chat:imagePaste`, Alt+V on Windows) from a fixed setting, and logs the text of a clipboard write. It reads and writes no clipboard and starts no PowerShell. It is a test tool: the terminal tests put the folder of its binary, `powershell.exe`, first on the launch's PATH (fixtures/terminal/image-paste-120x40.json).

```sh
cargo build --release --locked --manifest-path tools/clipboard-stand-in/Cargo.toml --target-dir tools/clipboard-stand-in/target
```

| Variable | Effect |
| --- | --- |
| `CLIPBOARD_STAND_IN` | Use `image=<PNG file>`, `images=<PNG file>;<PNG file>...` (each image read answers the next file, then the last one again; it counts the reads that `CLIPBOARD_STAND_IN_LOG` holds), `text=<words>`, `empty` or `slow-empty` (an empty clipboard whose text read takes 700 ms). |
| `CLIPBOARD_STAND_IN_LATE_MS` | Answer that many milliseconds late, as on a busy machine. |
| `CLIPBOARD_STAND_IN_LOG` | Append one JSON line for each call here: `{"args": [...], "exit": <code>, "answer": <what was done>}`, with `"stdin": <text>` for a clipboard write, and `"unixMs"`, when the call was made in milliseconds since the Unix epoch. |

The commands:

- A `-Command` text with `[System.Windows.Forms.Clipboard]::GetImage()`: with `image=<file>` (or the file `images=` gives this read), the file is copied to the path in `$img.Save('<path>', ...)` (a PowerShell single-quoted literal) and the exit code is 0; otherwise the exit code is 2, as the command's own when the clipboard holds no image.
- A `-Command` text with `Get-Clipboard`: with `text=<words>`, the words and CRLF on stdout; otherwise nothing. The exit code is 0.
- A `-Command` text with `Set-Clipboard`, the comparator's clipboard write: the text on stdin is read and logged, and the exit code is 0.
- Anything else: exit code 1.

The variables have no `RYUZI_` prefix, since a test runner may remove those.
