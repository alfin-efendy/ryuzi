//! The clipboard read of the image paste key (`chat:imagePaste`) and the store of a pasted image,
//! as the comparator does both on Windows (chunk-5kd81x6n.js `EJe`, chunk-g2fmx5fx.js `sGt`,
//! chunk-bctwy7r5.js; fixtures/terminal/image-paste-120x40.json). `powershell`, found through
//! PATH, saves the clipboard's image as a PNG in a new folder of the temporary directory, which is
//! read and then removed; without an image a second `powershell` prints the clipboard's text.
//! A stand-in first on PATH answers both in the tests (tools/clipboard-stand-in). On other systems
//! the image paste key reads nothing here. A right click reads the text alone, on WSL and Linux
//! too ([`text`]).

use std::path::{Path, PathBuf};

use base64::{engine::general_purpose::STANDARD, Engine};

use crate::domain::action::Image;

/// What the clipboard held for the image paste key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Clipboard {
    /// An image, as the bytes of its file.
    Image(Vec<u8>),
    /// Text, its line ends made LF and one final LF taken off.
    Text(String),
    /// Neither, or text that looks like binary data.
    Nothing,
}

/// The exit code of the image command when the clipboard holds no image.
const NO_IMAGE: i32 = 2;

/// The command that prints the clipboard's text.
pub const TEXT_COMMAND: &str =
    "[Console]::OutputEncoding = [Text.Encoding]::UTF8; Get-Clipboard -Raw";

/// The command that saves the clipboard's image to `path` as a PNG, or exits with [`NO_IMAGE`];
/// `None` for a path PowerShell cannot quote safely, one with a character from U+2018 to U+201F,
/// which its tokenizer takes as a quote.
pub fn image_command(path: &Path) -> Option<String> {
    let path = path.to_string_lossy();
    if path.chars().any(|c| ('\u{2018}'..='\u{201f}').contains(&c)) {
        return None;
    }
    let quoted = format!("'{}'", path.replace('\'', "''"));
    Some(format!(
        "$ErrorActionPreference = 'Stop'; try {{ Add-Type -AssemblyName System.Windows.Forms; \
         $img = [System.Windows.Forms.Clipboard]::GetImage() }} catch {{ exit {NO_IMAGE} }}; \
         if ($null -eq $img) {{ exit {NO_IMAGE} }}; \
         $img.Save({quoted}, [System.Drawing.Imaging.ImageFormat]::Png)"
    ))
}

/// The arguments of the image command, after `powershell`.
pub fn image_arguments(command: &str) -> [&str; 5] {
    ["-NoProfile", "-NonInteractive", "-Sta", "-Command", command]
}

/// The arguments of the text command, after `powershell`.
pub fn text_arguments() -> [&'static str; 4] {
    ["-NoProfile", "-NonInteractive", "-Command", TEXT_COMMAND]
}

/// The clipboard's image, scaled to the limits ([`pasted`]), else its text, else nothing. The
/// image is saved in
/// `<temporary>/ryuzi-paste-<32 hex digits>/clipboard.png`, the comparator's `claude-paste-`
/// folder under Ryuzi's name (ADR 0019), which is removed with the file once read.
pub fn read() -> Clipboard {
    if let Some(image) = read_image().and_then(pasted) {
        return Clipboard::Image(image);
    }
    let text = if cfg!(windows) {
        read_text(System::Windows)
    } else {
        None
    };
    match text {
        Some(text) if !text.is_empty() && !binary(&text) => Clipboard::Text(text),
        _ => Clipboard::Nothing,
    }
}

/// The clipboard's text alone, as a right click pastes it: none when it is empty, and none in an
/// SSH session, named by `SSH_CONNECTION`, whose machine's clipboard is not the one the user
/// copied to (chunk-g2fmx5fx.js `sGt`, `K8o`).
pub fn text() -> Option<String> {
    if std::env::var_os("SSH_CONNECTION").is_some_and(|value| !value.is_empty()) {
        return None;
    }
    read_text(System::current()?).filter(|text| !text.is_empty())
}

#[cfg(windows)]
fn read_image() -> Option<Vec<u8>> {
    use std::time::Duration;
    let root = super::temporary::directory()?.parent()?.to_path_buf();
    let folder = root.join(format!("ryuzi-paste-{}", random_hex()?));
    let file = folder.join("clipboard.png");
    let command = image_command(&file)?;
    std::fs::create_dir_all(&folder).ok()?;
    let ran = run(
        "powershell",
        &image_arguments(&command),
        Duration::from_secs(30),
    );
    // Any other exit, NO_IMAGE among them, reads no image.
    let image = match ran {
        Some((0, _)) => std::fs::read(&file).ok().filter(|bytes| !bytes.is_empty()),
        _ => None,
    };
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_dir(&folder);
    image
}

#[cfg(not(windows))]
fn read_image() -> Option<Vec<u8>> {
    None
}

/// The clipboard's picture as a paste keeps it: scaled to the limits when a side is over them;
/// none, as if the clipboard held no picture, when it cannot be sent (chunk-5kd81x6n.js `EJe`;
/// ADR 0095).
fn pasted(bytes: Vec<u8>) -> Option<Vec<u8>> {
    match super::picture::scale(&bytes) {
        Ok(Some(fitted)) => Some(fitted.bytes),
        Ok(None) => Some(bytes),
        Err(_) => None,
    }
}

/// How long the command that reads the text may take. The test build gives the stand-in that
/// `CLIPBOARD_STAND_IN` sets up a minute: a busy machine can take longer than the limit to start it.
fn text_limit() -> std::time::Duration {
    #[cfg(feature = "testing")]
    if std::env::var_os("CLIPBOARD_STAND_IN").is_some() {
        return std::time::Duration::from_secs(60);
    }
    std::time::Duration::from_secs(2)
}

fn read_text(system: System) -> Option<String> {
    text_from(system, |program, args| run(program, args, text_limit()))
}

/// The systems whose clipboard text a right click pastes (chunk-2qqmv79k.js `E`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum System {
    Windows,
    Wsl,
    Linux,
}

impl System {
    /// `None` on a system where a right click pastes nothing.
    fn current() -> Option<System> {
        let set = |name| std::env::var_os(name).is_some_and(|value| !value.is_empty());
        let wsl_kernel = || {
            std::fs::read_to_string("/proc/version").is_ok_and(|version| {
                let version = version.to_lowercase();
                version.contains("microsoft") || version.contains("wsl")
            })
        };
        if cfg!(windows) {
            Some(System::Windows)
        } else if !cfg!(target_os = "linux") {
            None
        } else if set("WSL_DISTRO_NAME") || set("WSL_INTEROP") || wsl_kernel() {
            Some(System::Wsl)
        } else {
            Some(System::Linux)
        }
    }
}

/// The clipboard's text on `system`, where `run` runs a program and gives its exit code and
/// stdout: the output of the first program that succeeds (chunk-g2fmx5fx.js `sGt`). WSL reads
/// the clipboard of Windows. Only text from Windows has its line ends changed.
fn text_from(
    system: System,
    mut run: impl FnMut(&str, &[&str]) -> Option<(i32, Vec<u8>)>,
) -> Option<String> {
    let powershell = text_arguments();
    let programs: &[(&str, &[&str])] = match system {
        System::Windows => &[("powershell", &powershell)],
        System::Wsl => &[("powershell.exe", &powershell)],
        System::Linux => &[
            ("wl-paste", &["--no-newline"]),
            ("xclip", &["-selection", "clipboard", "-o"]),
            ("xsel", &["--clipboard", "--output"]),
        ],
    };
    let out = programs
        .iter()
        .find_map(|(program, args)| match run(program, args) {
            Some((0, out)) => Some(out),
            _ => None,
        })?;
    let text = String::from_utf8_lossy(&out);
    Some(match system {
        System::Linux => text.into_owned(),
        System::Windows | System::Wsl => normalize(&text),
    })
}

/// CRLF made LF, and one final LF taken off.
fn normalize(text: &str) -> String {
    let text = text.replace("\r\n", "\n");
    text.strip_suffix('\n').unwrap_or(&text).to_owned()
}

/// Whether clipboard text looks like binary data: it holds a NUL, or more than one in twenty of
/// its first 4096 characters, when there are at least 32, are replacement characters.
fn binary(text: &str) -> bool {
    if text.contains('\0') {
        return true;
    }
    let head: Vec<char> = text.chars().take(4096).collect();
    if head.len() < 32 {
        return false;
    }
    let replaced = head.iter().filter(|c| **c == '\u{fffd}').count();
    replaced as f64 / head.len() as f64 > 0.05
}

/// Runs `program` with `args`, stdin empty and stderr dropped, and returns its exit code and
/// stdout, or `None` when it could not start or ran past `limit` and was stopped.
fn run(program: &str, args: &[&str], limit: std::time::Duration) -> Option<(i32, Vec<u8>)> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::time::Instant;
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = stdout.read_to_end(&mut out);
        out
    });
    let deadline = Instant::now() + limit;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(5))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        };
    };
    let out = reader.join().unwrap_or_default();
    Some((status?.code()?, out))
}

#[cfg(windows)]
fn random_hex() -> Option<String> {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0u8; 16];
    SystemRandom::new().fill(&mut bytes).ok()?;
    Some(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The media type of an image file, from its first bytes: PNG, JPEG, GIF or WebP, else PNG.
pub fn media_type(bytes: &[u8]) -> &'static str {
    match bytes {
        [0xff, 0xd8, 0xff, ..] => "image/jpeg",
        [b'G', b'I', b'F', b'8', ..] => "image/gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        _ => "image/png",
    }
}

/// An image file's bytes as a request carries them: its media type and its bytes in base64,
/// fitted to the limits, so one over 512,000 bytes goes as a JPEG (chunk-2x0z8mdn.js `qI`; ADR
/// 0095), else unchanged.
pub fn image(bytes: &[u8]) -> Image {
    match super::picture::fit(bytes) {
        Ok(Some(fitted)) => fitted.image(),
        _ => Image {
            media_type: media_type(bytes).to_owned(),
            data: STANDARD.encode(bytes),
        },
    }
}

/// Where a Session keeps the image pasted as number `id`:
/// `<temporary>/ryuzi/<working directory's folder>/<session>/images/<id>.<extension>`, the
/// comparator's `claude/` folder under Ryuzi's name (ADR 0019), beside the Session's task output.
pub fn image_path(cwd: &Path, session: &str, id: usize, media_type: &str) -> Option<PathBuf> {
    let extension = match media_type {
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => "png",
    };
    Some(
        super::temporary::directory()?
            .join(super::tools::folder_key(cwd))
            .join(session)
            .join("images")
            .join(format!("{id}.{extension}")),
    )
}

/// The pasted images a launch stored. They exist only during the launch: once it ends each file
/// is removed, then its folder and the two above it, each only while empty, so that at most an
/// empty `ryuzi/` is left (ADR 0019).
#[derive(Debug, Default)]
pub struct StoredImages {
    files: Vec<PathBuf>,
}

impl StoredImages {
    /// Saves a pasted image's file where [`image_path`] says, and returns that path; `None` when
    /// it could not be written.
    pub fn store(&mut self, cwd: &Path, session: &str, id: usize, bytes: &[u8]) -> Option<PathBuf> {
        let path = image_path(cwd, session, id, media_type(bytes))?;
        std::fs::create_dir_all(path.parent()?).ok()?;
        std::fs::write(&path, bytes).ok()?;
        self.files.push(path.clone());
        Some(path)
    }
}

impl Drop for StoredImages {
    fn drop(&mut self) {
        for file in self.files.drain(..) {
            let _ = std::fs::remove_file(&file);
            // images/, the Session's folder and the working directory's folder.
            for folder in file.ancestors().skip(1).take(3) {
                if std::fs::remove_dir(folder).is_err() {
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// fixtures/terminal/image-paste-120x40.json, `clipboard`: the commands as the stand-in
    /// logged them.
    #[test]
    fn the_commands_are_the_comparators() {
        let command = image_command(Path::new(r"C:\T\ryuzi-0a\clipboard.png")).unwrap();
        assert_eq!(
            command,
            "$ErrorActionPreference = 'Stop'; try { Add-Type -AssemblyName System.Windows.Forms; \
             $img = [System.Windows.Forms.Clipboard]::GetImage() } catch { exit 2 }; \
             if ($null -eq $img) { exit 2 }; \
             $img.Save('C:\\T\\ryuzi-0a\\clipboard.png', [System.Drawing.Imaging.ImageFormat]::Png)"
        );
        assert_eq!(
            image_arguments(&command)[..4],
            ["-NoProfile", "-NonInteractive", "-Sta", "-Command"]
        );
        assert_eq!(
            text_arguments(),
            [
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "[Console]::OutputEncoding = [Text.Encoding]::UTF8; Get-Clipboard -Raw"
            ]
        );
    }

    #[test]
    fn a_path_is_quoted_for_powershell() {
        let command = image_command(Path::new(r"C:\it's\clipboard.png")).unwrap();
        assert!(command.contains(r"$img.Save('C:\it''s\clipboard.png', "));
        assert_eq!(
            image_command(Path::new("C:\\a\u{2019}b\\clipboard.png")),
            None
        );
    }

    #[test]
    fn clipboard_text_loses_one_final_line_end() {
        assert_eq!(normalize("clipboard words\r\n"), "clipboard words");
        assert_eq!(normalize("a\r\nb\r\n\r\n"), "a\nb\n");
        assert_eq!(normalize(""), "");
    }

    /// The programs [`text_from`] ran on `system`, each with its arguments, and what it read.
    /// `answers` names the programs that are there, with their exit code and output.
    fn reads(
        system: System,
        answers: &[(&str, i32, &str)],
    ) -> (Vec<(String, String)>, Option<String>) {
        let mut ran = Vec::new();
        let text = text_from(system, |program, args| {
            ran.push((program.to_owned(), args.join(" ")));
            let (_, code, out) = answers.iter().find(|(name, ..)| *name == program)?;
            Some((*code, out.as_bytes().to_vec()))
        });
        (ran, text)
    }

    /// chunk-g2fmx5fx.js `sGt`: WSL reads the clipboard of Windows, and its text as Windows
    /// does.
    #[test]
    fn windows_and_wsl_read_the_text_through_powershell() {
        let args = format!("-NoProfile -NonInteractive -Command {TEXT_COMMAND}");
        for (system, program) in [
            (System::Windows, "powershell"),
            (System::Wsl, "powershell.exe"),
        ] {
            assert_eq!(
                reads(system, &[(program, 0, "one\r\ntwo\r\n")]),
                (
                    vec![(program.to_owned(), args.clone())],
                    Some("one\ntwo".into())
                )
            );
            assert_eq!(reads(system, &[(program, 1, "words")]).1, None);
            assert_eq!(reads(system, &[]).1, None);
        }
    }

    /// chunk-g2fmx5fx.js `sGt`: the first program that succeeds answers, with its output
    /// unchanged; an empty output is an answer too.
    #[test]
    fn linux_reads_the_text_of_the_first_program_that_answers() {
        let wayland = ("wl-paste".to_owned(), "--no-newline".to_owned());
        let xclip = ("xclip".to_owned(), "-selection clipboard -o".to_owned());
        let xsel = ("xsel".to_owned(), "--clipboard --output".to_owned());
        let all = vec![wayland.clone(), xclip.clone(), xsel];
        assert_eq!(
            reads(
                System::Linux,
                &[("wl-paste", 0, "one\ntwo\n"), ("xclip", 0, "no")]
            ),
            (vec![wayland.clone()], Some("one\ntwo\n".into()))
        );
        assert_eq!(
            reads(System::Linux, &[("wl-paste", 1, "no"), ("xclip", 0, "x")]),
            (vec![wayland.clone(), xclip], Some("x".into()))
        );
        assert_eq!(
            reads(System::Linux, &[("xsel", 0, "words")]),
            (all.clone(), Some("words".into()))
        );
        assert_eq!(
            reads(System::Linux, &[("wl-paste", 0, ""), ("xclip", 0, "no")]),
            (vec![wayland], Some(String::new()))
        );
        assert_eq!(reads(System::Linux, &[]), (all, None));
    }

    #[test]
    fn binary_text_is_not_pasted() {
        assert!(binary("a\0b"));
        assert!(!binary("\u{fffd}\u{fffd}"));
        let mostly = "\u{fffd}".repeat(4) + &"x".repeat(40);
        assert!(binary(&mostly));
        assert!(!binary(&"x".repeat(40)));
    }

    /// A PNG of `width` by `height` pixels of one colour.
    fn solid_png(width: u32, height: u32) -> Vec<u8> {
        let pixels = image::RgbImage::from_pixel(width, height, image::Rgb([40, 90, 160]));
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgb8(pixels)
            .write_with_encoder(image::codecs::png::PngEncoder::new(&mut bytes))
            .unwrap();
        bytes
    }

    /// A pasted picture over 2000 pixels on a side is kept scaled down, as the reference keeps the
    /// picture it read (chunk-5kd81x6n.js `EJe`; the recorded 3000x1200 went as a 2000x800 PNG,
    /// tests/fixtures/terminal/image-paste-120x40.json, `images.big`), and sent so; one within the
    /// limit is kept as it is, and one that cannot be sent is no picture.
    #[test]
    fn a_pasted_picture_over_the_limit_is_kept_scaled() {
        let big = solid_png(3000, 12);
        let kept = pasted(big.clone()).unwrap();
        let size = crate::domain::image::size(&kept).map(|size| (size.width, size.height));
        assert_eq!((media_type(&kept), size), ("image/png", Some((2000, 8))));
        assert_eq!(image(&big).data, STANDARD.encode(&kept));
        let small = solid_png(60, 30);
        assert_eq!(pasted(small.clone()), Some(small));
        let mut broken = big;
        broken.truncate(broken.len() / 2);
        assert_eq!(pasted(broken), None);
    }

    #[test]
    fn an_image_is_sent_as_its_bytes() {
        let png = b"\x89PNG\r\n\x1a\nrest";
        assert_eq!(
            image(png),
            Image {
                media_type: "image/png".into(),
                data: STANDARD.encode(png),
            }
        );
    }

    /// A stored image is there until the launch ends, and then nothing below `ryuzi/` is left.
    #[test]
    fn stored_images_are_gone_when_the_launch_ends() {
        let root = std::env::temp_dir().join(format!("ryuzi-unit-images-{}", std::process::id()));
        let ryuzi = root.join("ryuzi");
        std::fs::create_dir_all(&ryuzi).unwrap();
        let path = image_path(Path::new(r"C:\work"), "session", 3, "image/png").unwrap();
        let relative = path
            .strip_prefix(super::super::temporary::directory().unwrap())
            .unwrap();
        let path = ryuzi.join(relative);
        let mut stored = StoredImages::default();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"png").unwrap();
        stored.files.push(path.clone());
        assert!(path.ends_with(Path::new("session").join("images").join("3.png")));
        drop(stored);
        assert!(!path.exists());
        assert_eq!(std::fs::read_dir(&ryuzi).unwrap().count(), 0);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn media_types_come_from_the_first_bytes() {
        assert_eq!(media_type(b"\x89PNG\r\n\x1a\n"), "image/png");
        assert_eq!(media_type(&[0xff, 0xd8, 0xff, 0xe0]), "image/jpeg");
        assert_eq!(media_type(b"GIF89a"), "image/gif");
        assert_eq!(media_type(b"RIFF\0\0\0\0WEBPVP8 "), "image/webp");
    }
}
