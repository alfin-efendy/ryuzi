//! The custom themes of the profile's `themes` folder (ADR 0004): one JSON file a theme,
//! `<slug>.json`, holding the theme's `name`, the built-in theme it is `base`d on and the colour
//! `overrides` of its tokens (fixtures/terminal/custom-themes-and-highlighting-120x40.json,
//! newCustomTheme and themesFolder). Which tokens and colours count is the terminal's to say; a
//! file is only read and written here.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::{profile, safe_mode};

/// The largest theme file that is read, in bytes; a larger one is skipped.
pub const MAX_BYTES: u64 = 262_144;

/// A theme file that was read: its slug (the file name without `.json`), its `name` and `base`
/// when they are strings, and its overrides whose values are strings, in the file's order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThemeFile {
    pub slug: String,
    pub name: Option<String>,
    pub base: Option<String>,
    pub overrides: Vec<(String, String)>,
}

/// A theme file that was not read, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Skipped {
    /// Larger than [`MAX_BYTES`].
    TooLarge { file: PathBuf, bytes: u64 },
    /// Not readable, or not a JSON object.
    Invalid { file: PathBuf, error: String },
}

/// The profile's themes folder.
pub fn folder() -> Option<PathBuf> {
    profile::data_dir().map(|dir| dir.join("themes"))
}

/// The theme files of the profile's themes folder, by file name, and the files skipped; none in
/// safe mode.
pub fn read() -> (Vec<ThemeFile>, Vec<Skipped>) {
    let folder = folder().filter(|_| !safe_mode::on());
    folder.map(|folder| read_in(&folder)).unwrap_or_default()
}

fn read_in(folder: &Path) -> (Vec<ThemeFile>, Vec<Skipped>) {
    let mut files: Vec<PathBuf> = match fs::read_dir(folder) {
        Ok(entries) => entries
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "json")
            })
            .collect(),
        Err(_) => return (Vec::new(), Vec::new()),
    };
    files.sort();
    let (mut themes, mut skipped) = (Vec::new(), Vec::new());
    for file in files {
        match read_file(&file) {
            Ok(theme) => themes.push(theme),
            Err(reason) => skipped.push(reason),
        }
    }
    (themes, skipped)
}

fn read_file(file: &Path) -> Result<ThemeFile, Skipped> {
    let invalid = |error: String| Skipped::Invalid {
        file: file.to_owned(),
        error,
    };
    let bytes = fs::metadata(file)
        .map_err(|error| invalid(error.to_string()))?
        .len();
    if bytes > MAX_BYTES {
        return Err(Skipped::TooLarge {
            file: file.to_owned(),
            bytes,
        });
    }
    let text = fs::read(file).map_err(|error| invalid(error.to_string()))?;
    let Value::Object(content) =
        serde_json::from_slice(&text).map_err(|error| invalid(error.to_string()))?
    else {
        return Err(invalid("not a JSON object".to_owned()));
    };
    let text = |key: &str| content.get(key).and_then(Value::as_str).map(str::to_owned);
    let overrides = content
        .get("overrides")
        .and_then(Value::as_object)
        .map(|overrides| {
            overrides
                .iter()
                .filter_map(|(token, value)| Some((token.clone(), value.as_str()?.to_owned())))
                .collect()
        })
        .unwrap_or_default();
    Ok(ThemeFile {
        slug: file
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default(),
        name: text("name"),
        base: text("base"),
        overrides,
    })
}

/// Writes the theme `slug` to the profile's themes folder, making the folder, and returns the
/// file's path.
pub fn write(theme: &ThemeFile) -> io::Result<PathBuf> {
    let folder = folder().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no profile"))?;
    write_in(&folder, theme)
}

/// As `write`, in `folder`: `name`, `base` and `overrides`, two-space indents and a final line
/// feed, as the comparator writes it (newCustomTheme.themeFileAfter).
fn write_in(folder: &Path, theme: &ThemeFile) -> io::Result<PathBuf> {
    let mut content = Map::new();
    for (key, value) in [("name", &theme.name), ("base", &theme.base)] {
        if let Some(value) = value {
            content.insert(key.into(), value.as_str().into());
        }
    }
    let overrides: Map<String, Value> = theme
        .overrides
        .iter()
        .map(|(token, value)| (token.clone(), value.as_str().into()))
        .collect();
    content.insert("overrides".into(), Value::Object(overrides));
    let mut text = serde_json::to_string_pretty(&Value::Object(content))?;
    text.push('\n');
    fs::create_dir_all(folder)?;
    let file = folder.join(format!("{}.json", theme.slug));
    fs::write(&file, text)?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Value {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/terminal/custom-themes-and-highlighting-120x40.json");
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
    }

    /// A file of invalid JSON and one larger than 262144 bytes are skipped; the valid file is
    /// read with every override whose value is a string (themesFolder).
    #[test]
    fn invalid_and_oversized_files_are_skipped() {
        let fixture = fixture();
        let recorded = &fixture["themesFolder"]["themesFolder"];
        let scratch = profile::tests::Scratch::new("themes-folder");
        let folder = scratch.0.join("themes");
        fs::create_dir_all(&folder).unwrap();
        let good = serde_json::to_string_pretty(&recorded["good.json"]).unwrap();
        fs::write(folder.join("good.json"), good).unwrap();
        fs::write(
            folder.join("bad.json"),
            recorded["bad.json"]["text"].as_str().unwrap(),
        )
        .unwrap();
        let big = recorded["big.json"]["text"]
            .as_str()
            .unwrap()
            .replace("<262200 x>", &"x".repeat(262_200));
        fs::write(folder.join("big.json"), big).unwrap();
        // Exactly the limit is read; a byte more is not.
        let (head, tail) = (r#"{"name": "edge", "pad": ""#, r#""}"#);
        let pad = "y".repeat(262_144 - head.len() - tail.len());
        let edge = format!("{head}{pad}{tail}");
        assert_eq!(edge.len(), 262_144);
        fs::write(folder.join("edge.json"), &edge).unwrap();
        fs::write(folder.join("over.json"), format!("{edge} ")).unwrap();
        fs::write(folder.join("list.json"), "[]").unwrap();
        fs::write(folder.join("notes.txt"), "{}").unwrap();

        let (themes, skipped) = read_in(&folder);
        assert_eq!(
            themes,
            [
                ThemeFile {
                    slug: "edge".into(),
                    name: Some("edge".into()),
                    base: None,
                    overrides: Vec::new(),
                },
                ThemeFile {
                    slug: "good".into(),
                    name: Some("Good Theme".into()),
                    base: Some("light".into()),
                    overrides: vec![
                        ("autoAccept".into(), "#00ff00".into()),
                        ("notAToken".into(), "#123456".into()),
                        ("background".into(), "blue-ish".into()),
                    ],
                },
            ]
        );
        let names: Vec<String> = skipped
            .iter()
            .map(|skipped| match skipped {
                Skipped::TooLarge { file, bytes } => {
                    format!("{} {bytes}", file.file_name().unwrap().to_string_lossy())
                }
                Skipped::Invalid { file, .. } => {
                    file.file_name().unwrap().to_string_lossy().into_owned()
                }
            })
            .collect();
        let big_bytes = fs::metadata(folder.join("big.json")).unwrap().len();
        assert_eq!(
            names,
            [
                "bad.json".to_owned(),
                format!("big.json {big_bytes}"),
                "list.json".to_owned(),
                "over.json 262145".to_owned(),
            ]
        );
    }

    /// The new theme's file as the comparator wrote it (newCustomTheme.themeFileAfter), and the
    /// folder made for it.
    #[test]
    fn a_theme_is_written_as_recorded() {
        let fixture = fixture();
        let scratch = profile::tests::Scratch::new("themes-write");
        let folder = scratch.0.join("themes");
        let theme = ThemeFile {
            slug: "my-theme".into(),
            name: Some("my-theme".into()),
            base: Some("dark".into()),
            overrides: vec![("autoAccept".into(), "#ff0000".into())],
        };
        let file = write_in(&folder, &theme).unwrap();
        assert_eq!(file, folder.join("my-theme.json"));
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            fixture["newCustomTheme"]["themeFileAfter"]
                .as_str()
                .unwrap()
        );
        assert_eq!(read_in(&folder).0, [theme]);
        let empty = ThemeFile {
            overrides: Vec::new(),
            ..ThemeFile::default()
        };
        let file = write_in(
            &folder,
            &ThemeFile {
                slug: "plain".into(),
                name: Some("plain".into()),
                base: Some("light".into()),
                ..empty
            },
        )
        .unwrap();
        assert_eq!(
            fs::read_to_string(file).unwrap(),
            "{\n  \"name\": \"plain\",\n  \"base\": \"light\",\n  \"overrides\": {}\n}\n"
        );
    }
}
