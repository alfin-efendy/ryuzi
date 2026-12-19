//! Custom themes: the colour tokens a theme file overrides, each base's preset of every token, the
//! colours a value names, and a theme as read from its file
//! (fixtures/terminal/custom-themes-and-highlighting-120x40.json, editorTokens, editorPresets and
//! customOverrides).

use ratatui::style::Color;

use crate::adapters::output::themes::ThemeFile;

/// The built-in themes a custom theme is based on, in the order of [`PRESETS`].
pub(in super::super) const BASES: [&str; 6] = [
    "dark",
    "light",
    "dark-daltonized",
    "light-daltonized",
    "dark-ansi",
    "light-ansi",
];

const PRESETS: [&[&str; 72]; 6] = [
    &DARK,
    &LIGHT,
    &DARK_DALTONIZED,
    &LIGHT_DALTONIZED,
    &DARK_ANSI,
    &LIGHT_ANSI,
];

/// The index of the token `name`.
pub(in super::super) fn token(name: &str) -> Option<usize> {
    TOKENS.iter().position(|token| *token == name)
}

/// The base `value` names, when it is one.
pub(in super::super) fn base(value: &str) -> Option<&'static str> {
    BASES.iter().copied().find(|base| *base == value)
}

/// The preset of `token` under `base`; the dark one for a base that is none.
pub(in super::super) fn preset(base: &str, token: usize) -> &'static str {
    let index = BASES.iter().position(|known| *known == base).unwrap_or(0);
    PRESETS[index][token]
}

/// The colour `value` names: `rgb(r,g,b)`, `#rrggbb`, `ansi256(n)` or `ansi:<name>`, as the
/// editor's field accepts them.
pub(in super::super) fn colour(value: &str) -> Option<Color> {
    let value = value.trim();
    if let Some(inner) = value
        .strip_prefix("rgb(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let parts: Vec<u8> = inner
            .split(',')
            .map(|part| part.trim().parse().ok())
            .collect::<Option<_>>()?;
        let [r, g, b] = parts[..] else { return None };
        return Some(Color::Rgb(r, g, b));
    }
    if let Some(digits) = value.strip_prefix('#') {
        if digits.len() != 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let number = u32::from_str_radix(digits, 16).ok()?;
        return Some(Color::Rgb(
            (number >> 16) as u8,
            (number >> 8) as u8,
            number as u8,
        ));
    }
    if let Some(inner) = value
        .strip_prefix("ansi256(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        return inner.trim().parse().ok().map(Color::Indexed);
    }
    let name = value.strip_prefix("ansi:")?;
    let index = ANSI.iter().position(|known| *known == name)?;
    Some(Color::Indexed(index as u8))
}

/// The sixteen ANSI colours by name, in their palette order.
const ANSI: [&str; 16] = [
    "black",
    "red",
    "green",
    "yellow",
    "blue",
    "magenta",
    "cyan",
    "white",
    "blackBright",
    "redBright",
    "greenBright",
    "yellowBright",
    "blueBright",
    "magentaBright",
    "cyanBright",
    "whiteBright",
];

/// `value` as the editor's emptied field shows it: a true colour as `#rrggbb`, any other value as
/// it is.
pub(in super::super) fn placeholder(value: &str) -> String {
    match colour(value) {
        Some(Color::Rgb(r, g, b)) => format!("#{r:02x}{g:02x}{b:02x}"),
        _ => value.to_owned(),
    }
}

/// The file name a theme named `name` is saved under, without `.json`: its ASCII letters and digits in
/// lower case, every other run of characters one '-', none at either end; `theme` when nothing
/// is left, as the name step shows before a name is typed.
/// A taken slug gets the first free suffix starting at 2 (chunk-yrrzxwd3.js, en).
pub(super) fn slug(name: &str, existing: &[Custom]) -> String {
    let mut slug = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    let stem = if slug.is_empty() { "theme" } else { slug };
    let mut candidate = stem.to_owned();
    let mut suffix = 2;
    while existing.iter().any(|theme| theme.slug == candidate) {
        candidate = format!("{stem}-{suffix}");
        suffix += 1;
    }
    candidate
}

/// A custom theme: its file's slug, its name, its base and the tokens it overrides with a colour,
/// in the file's order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in super::super) struct Custom {
    pub slug: String,
    pub name: String,
    pub base: &'static str,
    pub overrides: Vec<(usize, String)>,
}

impl Custom {
    /// A new theme named `name` on `base`, with no override.
    pub fn new(name: &str, base: &'static str, existing: &[Custom]) -> Custom {
        Custom {
            slug: slug(name, existing),
            name: name.to_owned(),
            base,
            overrides: Vec::new(),
        }
    }

    /// The theme a file holds. An override whose token the editor does not list, or whose value
    /// names no colour, is dropped (themesFolder: '1 color customized'); a file with no name is
    /// named by its slug, and one whose base is no built-in theme is based on dark.
    pub fn read(file: ThemeFile) -> Custom {
        let overrides = file
            .overrides
            .into_iter()
            .filter(|(_, value)| colour(value).is_some())
            .filter_map(|(name, value)| Some((token(&name)?, value)))
            .collect();
        Custom {
            name: file.name.unwrap_or_else(|| file.slug.clone()),
            base: file.base.as_deref().and_then(base).unwrap_or(BASES[0]),
            slug: file.slug,
            overrides,
        }
    }

    /// The file that holds the theme.
    pub fn file(&self) -> ThemeFile {
        ThemeFile {
            slug: self.slug.clone(),
            name: Some(self.name.clone()),
            base: Some(self.base.to_owned()),
            overrides: self
                .overrides
                .iter()
                .map(|(token, value)| (TOKENS[*token].to_owned(), value.clone()))
                .collect(),
        }
    }

    /// The `theme` setting that chooses it.
    pub fn value(&self) -> String {
        format!("custom:{}", self.slug)
    }

    /// The override of `token`, when there is one.
    pub fn overridden(&self, token: usize) -> Option<&str> {
        self.overrides
            .iter()
            .find(|(known, _)| *known == token)
            .map(|(_, value)| value.as_str())
    }

    /// The value of `token`: its override, or its preset.
    pub fn current(&self, token: usize) -> &str {
        self.overridden(token)
            .unwrap_or_else(|| preset(self.base, token))
    }

    /// Overrides `token` with `value`, in its place when it was overridden already.
    pub fn set(&mut self, token: usize, value: String) {
        match self.overrides.iter_mut().find(|(known, _)| *known == token) {
            Some((_, old)) => *old = value,
            None => self.overrides.push((token, value)),
        }
    }

    /// Drops the override of `token`.
    pub fn reset(&mut self, token: usize) {
        self.overrides.retain(|(known, _)| *known != token);
    }
}

/// The colour tokens the editor lists, in its order (fixtures/terminal/custom-themes-and-highlighting-120x40.json,
/// editorTokens).
pub(super) const TOKENS: [&str; 72] = [
    "autoAccept",
    "autoAcceptShimmer",
    "background",
    "bashBorder",
    "bashMessageBackgroundColor",
    "blue_FOR_SUBAGENTS_ONLY",
    "briefLabelClaude",
    "briefLabelYou",
    "chromeYellow",
    "claude",
    "claudeBlueShimmer_FOR_SYSTEM_SPINNER",
    "claudeBlue_FOR_SYSTEM_SPINNER",
    "claudeShimmer",
    "clawd_background",
    "clawd_body",
    "composerSidebarBackground",
    "cyan_FOR_SUBAGENTS_ONLY",
    "diffAdded",
    "diffAddedDimmed",
    "diffAddedWord",
    "diffRemoved",
    "diffRemovedDimmed",
    "diffRemovedWord",
    "effortUltra",
    "error",
    "fastMode",
    "fastModeShimmer",
    "green_FOR_SUBAGENTS_ONLY",
    "ide",
    "inactive",
    "inactiveShimmer",
    "inverseText",
    "memoryBackgroundColor",
    "merged",
    "orange_FOR_SUBAGENTS_ONLY",
    "permission",
    "permissionShimmer",
    "pink_FOR_SUBAGENTS_ONLY",
    "planMode",
    "professionalBlue",
    "promptBorder",
    "promptBorderShimmer",
    "purple_FOR_SUBAGENTS_ONLY",
    "rainbow_blue",
    "rainbow_blue_shimmer",
    "rainbow_green",
    "rainbow_green_shimmer",
    "rainbow_indigo",
    "rainbow_indigo_shimmer",
    "rainbow_orange",
    "rainbow_orange_shimmer",
    "rainbow_red",
    "rainbow_red_shimmer",
    "rainbow_violet",
    "rainbow_violet_shimmer",
    "rainbow_yellow",
    "rainbow_yellow_shimmer",
    "rate_limit_empty",
    "rate_limit_fill",
    "red_FOR_SUBAGENTS_ONLY",
    "remember",
    "selectionBg",
    "skill",
    "subtle",
    "success",
    "suggestion",
    "text",
    "userMessageBackground",
    "userMessageBackgroundHover",
    "warning",
    "warningShimmer",
    "yellow_FOR_SUBAGENTS_ONLY",
];

/// Each token's preset under the dark base (editorPresets.dark.presets).
const DARK: [&str; 72] = [
    "rgb(175,135,255)",
    "rgb(208,180,255)",
    "rgb(0,204,204)",
    "rgb(253,93,177)",
    "rgb(65, 60, 65)",
    "rgb(106,155,204)",
    "rgb(215,119,87)",
    "rgb(122,180,232)",
    "rgb(251,188,4)",
    "rgb(215,119,87)",
    "rgb(177,195,255)",
    "rgb(147,165,255)",
    "rgb(235,159,127)",
    "rgb(0,0,0)",
    "rgb(215,119,87)",
    "rgb(38, 38, 38)",
    "rgb(8,145,178)",
    "rgb(34,92,43)",
    "rgb(71,88,74)",
    "rgb(56,166,96)",
    "rgb(122,41,54)",
    "rgb(105,72,77)",
    "rgb(179,89,107)",
    "rgb(175,135,255)",
    "rgb(255,107,128)",
    "rgb(255,120,20)",
    "rgb(255,165,70)",
    "rgb(22,163,74)",
    "rgb(71,130,200)",
    "rgb(153,153,153)",
    "rgb(193,193,193)",
    "rgb(0,0,0)",
    "rgb(55, 65, 70)",
    "rgb(175,135,255)",
    "rgb(217,119,87)",
    "rgb(177,185,249)",
    "rgb(207,215,255)",
    "rgb(196,102,134)",
    "rgb(72,150,140)",
    "rgb(106,155,204)",
    "rgb(136,136,136)",
    "rgb(166,166,166)",
    "rgb(130,125,189)",
    "rgb(130,170,220)",
    "rgb(180,205,240)",
    "rgb(145,200,130)",
    "rgb(185,230,180)",
    "rgb(155,130,200)",
    "rgb(195,180,230)",
    "rgb(245,139,87)",
    "rgb(255,185,137)",
    "rgb(235,95,87)",
    "rgb(250,155,147)",
    "rgb(200,130,180)",
    "rgb(230,180,210)",
    "rgb(250,195,95)",
    "rgb(255,225,155)",
    "rgb(80,83,112)",
    "rgb(177,185,249)",
    "rgb(220,38,38)",
    "rgb(177,185,249)",
    "rgb(38, 79, 120)",
    "rgb(175,135,255)",
    "rgb(80,80,80)",
    "rgb(78,186,101)",
    "rgb(177,185,249)",
    "rgb(255,255,255)",
    "rgb(55, 55, 55)",
    "rgb(70, 70, 70)",
    "rgb(255,193,7)",
    "rgb(255,223,57)",
    "rgb(202,138,4)",
];

/// Each token's preset under the light base (editorPresets.light.presets).
const LIGHT: [&str; 72] = [
    "rgb(135,0,255)",
    "rgb(208,180,255)",
    "rgb(0,153,153)",
    "rgb(255,0,135)",
    "rgb(250, 245, 250)",
    "rgb(106,155,204)",
    "rgb(215,119,87)",
    "rgb(37,99,235)",
    "rgb(251,188,4)",
    "rgb(215,119,87)",
    "rgb(117,135,255)",
    "rgb(87,105,247)",
    "rgb(245,149,117)",
    "rgb(0,0,0)",
    "rgb(215,119,87)",
    "rgb(245, 245, 245)",
    "rgb(8,145,178)",
    "rgb(105,219,124)",
    "rgb(199,225,203)",
    "rgb(47,157,68)",
    "rgb(255,168,180)",
    "rgb(253,210,216)",
    "rgb(209,69,75)",
    "rgb(135,0,255)",
    "rgb(171,43,63)",
    "rgb(255,106,0)",
    "rgb(255,150,50)",
    "rgb(22,163,74)",
    "rgb(71,130,200)",
    "rgb(102,102,102)",
    "rgb(142,142,142)",
    "rgb(255,255,255)",
    "rgb(230, 245, 250)",
    "rgb(135,0,255)",
    "rgb(217,119,87)",
    "rgb(87,105,247)",
    "rgb(137,155,255)",
    "rgb(196,102,134)",
    "rgb(0,102,102)",
    "rgb(106,155,204)",
    "rgb(138,138,138)",
    "rgb(183,183,183)",
    "rgb(130,125,189)",
    "rgb(130,170,220)",
    "rgb(180,205,240)",
    "rgb(145,200,130)",
    "rgb(185,230,180)",
    "rgb(155,130,200)",
    "rgb(195,180,230)",
    "rgb(245,139,87)",
    "rgb(255,185,137)",
    "rgb(235,95,87)",
    "rgb(250,155,147)",
    "rgb(200,130,180)",
    "rgb(230,180,210)",
    "rgb(250,195,95)",
    "rgb(255,225,155)",
    "rgb(213,218,253)",
    "rgb(87,105,247)",
    "rgb(220,38,38)",
    "rgb(0,0,255)",
    "rgb(180, 213, 255)",
    "rgb(135,0,255)",
    "rgb(175,175,175)",
    "rgb(44,122,57)",
    "rgb(87,105,247)",
    "rgb(0,0,0)",
    "rgb(240, 240, 240)",
    "rgb(252, 252, 252)",
    "rgb(150,108,30)",
    "rgb(200,158,80)",
    "rgb(202,138,4)",
];

/// Each token's preset under the dark-daltonized base (editorPresets.dark-daltonized.presets).
const DARK_DALTONIZED: [&str; 72] = [
    "rgb(175,135,255)",
    "rgb(208,180,255)",
    "rgb(0,204,204)",
    "rgb(51,153,255)",
    "rgb(65, 60, 65)",
    "rgb(102,178,255)",
    "rgb(255,153,51)",
    "rgb(122,180,232)",
    "rgb(251,188,4)",
    "rgb(255,153,51)",
    "rgb(183,224,255)",
    "rgb(153,204,255)",
    "rgb(255,183,101)",
    "rgb(0,0,0)",
    "rgb(215,119,87)",
    "rgb(38, 38, 38)",
    "rgb(102,204,204)",
    "rgb(0,68,102)",
    "rgb(62,81,91)",
    "rgb(0,119,179)",
    "rgb(102,0,0)",
    "rgb(62,44,44)",
    "rgb(179,0,0)",
    "rgb(175,135,255)",
    "rgb(255,102,102)",
    "rgb(255,120,20)",
    "rgb(255,165,70)",
    "rgb(102,255,102)",
    "rgb(71,130,200)",
    "rgb(153,153,153)",
    "rgb(193,193,193)",
    "rgb(0,0,0)",
    "rgb(55, 65, 70)",
    "rgb(175,135,255)",
    "rgb(255,178,102)",
    "rgb(153,204,255)",
    "rgb(183,224,255)",
    "rgb(255,153,204)",
    "rgb(102,153,153)",
    "rgb(106,155,204)",
    "rgb(136,136,136)",
    "rgb(166,166,166)",
    "rgb(178,102,255)",
    "rgb(130,170,220)",
    "rgb(180,205,240)",
    "rgb(145,200,130)",
    "rgb(185,230,180)",
    "rgb(155,130,200)",
    "rgb(195,180,230)",
    "rgb(245,139,87)",
    "rgb(255,185,137)",
    "rgb(235,95,87)",
    "rgb(250,155,147)",
    "rgb(200,130,180)",
    "rgb(230,180,210)",
    "rgb(250,195,95)",
    "rgb(255,225,155)",
    "rgb(69,92,115)",
    "rgb(153,204,255)",
    "rgb(255,102,102)",
    "rgb(153,204,255)",
    "rgb(38, 79, 120)",
    "rgb(175,135,255)",
    "rgb(80,80,80)",
    "rgb(51,153,255)",
    "rgb(153,204,255)",
    "rgb(255,255,255)",
    "rgb(55, 55, 55)",
    "rgb(70, 70, 70)",
    "rgb(255,204,0)",
    "rgb(255,234,50)",
    "rgb(255,255,102)",
];

/// Each token's preset under the light-daltonized base (editorPresets.light-daltonized.presets).
const LIGHT_DALTONIZED: [&str; 72] = [
    "rgb(135,0,255)",
    "rgb(208,180,255)",
    "rgb(0,153,153)",
    "rgb(0,102,204)",
    "rgb(250, 245, 250)",
    "rgb(0,102,204)",
    "rgb(255,153,51)",
    "rgb(37,99,235)",
    "rgb(251,188,4)",
    "rgb(255,153,51)",
    "rgb(101,152,255)",
    "rgb(51,102,255)",
    "rgb(255,183,101)",
    "rgb(0,0,0)",
    "rgb(215,119,87)",
    "rgb(235, 235, 235)",
    "rgb(0,178,178)",
    "rgb(153,204,255)",
    "rgb(209,231,253)",
    "rgb(51,102,204)",
    "rgb(255,204,204)",
    "rgb(255,233,233)",
    "rgb(153,51,51)",
    "rgb(135,0,255)",
    "rgb(204,0,0)",
    "rgb(255,106,0)",
    "rgb(255,150,50)",
    "rgb(0,204,0)",
    "rgb(71,130,200)",
    "rgb(102,102,102)",
    "rgb(142,142,142)",
    "rgb(255,255,255)",
    "rgb(230, 245, 250)",
    "rgb(135,0,255)",
    "rgb(255,128,0)",
    "rgb(51,102,255)",
    "rgb(101,152,255)",
    "rgb(255,102,178)",
    "rgb(51,102,102)",
    "rgb(106,155,204)",
    "rgb(138,138,138)",
    "rgb(183,183,183)",
    "rgb(128,0,128)",
    "rgb(130,170,220)",
    "rgb(180,205,240)",
    "rgb(145,200,130)",
    "rgb(185,230,180)",
    "rgb(155,130,200)",
    "rgb(195,180,230)",
    "rgb(245,139,87)",
    "rgb(255,185,137)",
    "rgb(235,95,87)",
    "rgb(250,155,147)",
    "rgb(200,130,180)",
    "rgb(230,180,210)",
    "rgb(250,195,95)",
    "rgb(255,225,155)",
    "rgb(204,217,255)",
    "rgb(51,102,255)",
    "rgb(204,0,0)",
    "rgb(51,102,255)",
    "rgb(180, 213, 255)",
    "rgb(135,0,255)",
    "rgb(175,175,175)",
    "rgb(0,102,153)",
    "rgb(51,102,255)",
    "rgb(0,0,0)",
    "rgb(220, 220, 220)",
    "rgb(232, 232, 232)",
    "rgb(255,153,0)",
    "rgb(255,183,50)",
    "rgb(255,204,0)",
];

/// Each token's preset under the dark-ansi base (editorPresets.dark-ansi.presets).
const DARK_ANSI: [&str; 72] = [
    "ansi:magentaBright",
    "ansi:magentaBright",
    "ansi:cyanBright",
    "ansi:magentaBright",
    "ansi:black",
    "ansi:blueBright",
    "ansi:redBright",
    "ansi:whiteBright",
    "ansi:yellowBright",
    "ansi:redBright",
    "ansi:blueBright",
    "ansi:blueBright",
    "ansi:yellowBright",
    "ansi:black",
    "ansi:redBright",
    "ansi:blackBright",
    "ansi:cyanBright",
    "ansi:green",
    "ansi:green",
    "ansi:greenBright",
    "ansi:red",
    "ansi:red",
    "ansi:redBright",
    "ansi:magentaBright",
    "ansi:redBright",
    "ansi:redBright",
    "ansi:redBright",
    "ansi:greenBright",
    "ansi:blue",
    "ansi:white",
    "ansi:whiteBright",
    "ansi:black",
    "ansi:blackBright",
    "ansi:magentaBright",
    "ansi:redBright",
    "ansi:blueBright",
    "ansi:blueBright",
    "ansi:magentaBright",
    "ansi:cyanBright",
    "rgb(106,155,204)",
    "ansi:white",
    "ansi:whiteBright",
    "ansi:magentaBright",
    "ansi:cyan",
    "ansi:cyanBright",
    "ansi:green",
    "ansi:greenBright",
    "ansi:blue",
    "ansi:blueBright",
    "ansi:redBright",
    "ansi:yellow",
    "ansi:red",
    "ansi:redBright",
    "ansi:magenta",
    "ansi:magentaBright",
    "ansi:yellow",
    "ansi:yellowBright",
    "ansi:blackBright",
    "ansi:yellow",
    "ansi:redBright",
    "ansi:blueBright",
    "ansi:blue",
    "ansi:magentaBright",
    "ansi:white",
    "ansi:greenBright",
    "ansi:blueBright",
    "ansi:whiteBright",
    "ansi:blackBright",
    "ansi:black",
    "ansi:yellowBright",
    "ansi:yellowBright",
    "ansi:yellowBright",
];

/// Each token's preset under the light-ansi base (editorPresets.light-ansi.presets).
const LIGHT_ANSI: [&str; 72] = [
    "ansi:magenta",
    "ansi:magentaBright",
    "ansi:cyan",
    "ansi:magenta",
    "ansi:whiteBright",
    "ansi:blue",
    "ansi:redBright",
    "ansi:blue",
    "ansi:yellow",
    "ansi:redBright",
    "ansi:blueBright",
    "ansi:blue",
    "ansi:yellowBright",
    "ansi:black",
    "ansi:redBright",
    "ansi:white",
    "ansi:cyan",
    "ansi:green",
    "ansi:green",
    "ansi:greenBright",
    "ansi:red",
    "ansi:red",
    "ansi:redBright",
    "ansi:magenta",
    "ansi:red",
    "ansi:red",
    "ansi:redBright",
    "ansi:green",
    "ansi:blueBright",
    "ansi:blackBright",
    "ansi:white",
    "ansi:white",
    "ansi:white",
    "ansi:magenta",
    "ansi:redBright",
    "ansi:blue",
    "ansi:blueBright",
    "ansi:magentaBright",
    "ansi:cyan",
    "ansi:blueBright",
    "ansi:white",
    "ansi:whiteBright",
    "ansi:magenta",
    "ansi:cyan",
    "ansi:cyanBright",
    "ansi:green",
    "ansi:greenBright",
    "ansi:blue",
    "ansi:blueBright",
    "ansi:redBright",
    "ansi:yellow",
    "ansi:red",
    "ansi:redBright",
    "ansi:magenta",
    "ansi:magentaBright",
    "ansi:yellow",
    "ansi:yellowBright",
    "ansi:white",
    "ansi:blue",
    "ansi:red",
    "ansi:blue",
    "ansi:cyan",
    "ansi:magenta",
    "ansi:blackBright",
    "ansi:green",
    "ansi:blue",
    "ansi:black",
    "ansi:white",
    "ansi:whiteBright",
    "ansi:yellow",
    "ansi:yellowBright",
    "ansi:yellow",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> serde_json::Value {
        serde_json::from_str(include_str!(
            "../../../../../../../tests/fixtures/terminal/custom-themes-and-highlighting-120x40.json"
        ))
        .unwrap()
    }

    /// The colour a swatch's recorded style names.
    fn recorded(style: &str) -> Color {
        let value = style.strip_prefix("fg=").unwrap();
        match value.strip_prefix('#') {
            Some(_) => colour(value).unwrap(),
            None => Color::Indexed(value.parse().unwrap()),
        }
    }

    /// Every token's preset under each base is the text the editor showed, and names the colour
    /// of its swatch (editorPresets).
    #[test]
    fn presets_are_the_recorded_ones_and_name_their_swatches() {
        let fixture = fixture();
        let presets = fixture["editorPresets"].as_object().unwrap();
        assert_eq!(presets.keys().collect::<Vec<_>>(), BASES);
        for (base, recorded_base) in presets {
            let texts = recorded_base["presets"].as_object().unwrap();
            assert_eq!(texts.keys().collect::<Vec<_>>(), TOKENS, "{base}");
            for (token, text) in texts {
                let index = super::token(token).unwrap();
                assert_eq!(
                    preset(base, index),
                    text.as_str().unwrap(),
                    "{base} {token}"
                );
                let swatch = recorded_base["swatches"][token].as_str().unwrap();
                assert_eq!(
                    colour(preset(base, index)),
                    Some(recorded(swatch)),
                    "{base} {token}"
                );
            }
            let based = recorded_base["nameStep"].as_str().unwrap();
            assert!(
                based.starts_with(&format!("  based on {base} · ")),
                "{based}"
            );
        }
    }

    /// The colours a value can name, at both ends of each form, and values that name none:
    /// the overrides case's last two tokens have seven hex digits and are dropped.
    #[test]
    fn values_name_colours_in_the_four_forms() {
        for (value, expected) in [
            ("rgb(175,135,255)", Some(Color::Rgb(175, 135, 255))),
            ("rgb(65, 60, 65)", Some(Color::Rgb(65, 60, 65))),
            ("rgb(0,0,256)", None),
            ("rgb(1,2)", None),
            ("#ff0000", Some(Color::Rgb(255, 0, 0))),
            ("#FF0000", Some(Color::Rgb(255, 0, 0))),
            ("#ff00", None),
            ("#1028a2", Some(Color::Rgb(0x10, 0x28, 0xa2))),
            ("#10548a2", None),
            ("ansi256(0)", Some(Color::Indexed(0))),
            ("ansi256(255)", Some(Color::Indexed(255))),
            ("ansi256(256)", None),
            ("ansi:black", Some(Color::Indexed(0))),
            ("ansi:whiteBright", Some(Color::Indexed(15))),
            ("ansi:purple", None),
            ("blue-ish", None),
            ("", None),
        ] {
            assert_eq!(colour(value), expected, "{value:?}");
        }
        let fixture = fixture();
        let after = &fixture["customOverrides"]["themeFileAfter"];
        let after: serde_json::Value = serde_json::from_str(after.as_str().unwrap()).unwrap();
        let file = ThemeFile {
            slug: "over".into(),
            name: Some("Over".into()),
            base: Some("dark".into()),
            overrides: fixture["customOverrides"]["themeFile"]["overrides"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(token, value)| (token.clone(), value.as_str().unwrap().to_owned()))
                .collect(),
        };
        let mut theme = Custom::read(file);
        assert_eq!(theme.overrides.len(), 70, "'70 colors customized'");
        // Tab on the first token (customOverrides, tab): the file the comparator wrote.
        theme.reset(0);
        let written = theme.file();
        let expected: Vec<(String, String)> = after["overrides"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(token, value)| (token.clone(), value.as_str().unwrap().to_owned()))
            .collect();
        assert_eq!(written.overrides, expected);
    }

    /// A file's override of a token the editor does not list, or of a value that names no
    /// colour, is dropped (themesFolder: 'Good Theme', '1 color customized').
    #[test]
    fn a_theme_file_keeps_only_its_colours_of_known_tokens() {
        let theme = Custom::read(ThemeFile {
            slug: "good".into(),
            name: Some("Good Theme".into()),
            base: Some("light".into()),
            overrides: vec![
                ("autoAccept".into(), "#00ff00".into()),
                ("notAToken".into(), "#123456".into()),
                ("background".into(), "blue-ish".into()),
            ],
        });
        assert_eq!(theme.overrides, [(0, "#00ff00".to_owned())]);
        assert_eq!((theme.name.as_str(), theme.base), ("Good Theme", "light"));
        assert_eq!(theme.value(), "custom:good");
        assert_eq!(theme.current(0), "#00ff00");
        assert_eq!(theme.current(2), "rgb(0,153,153)");
        let unnamed = Custom::read(ThemeFile {
            slug: "plain".into(),
            base: Some("auto".into()),
            ..ThemeFile::default()
        });
        assert_eq!((unnamed.name.as_str(), unnamed.base), ("plain", "dark"));
    }

    #[test]
    fn a_name_gives_its_file_name() {
        for (name, slug) in [
            ("my-theme", "my-theme"),
            ("", "theme"),
            ("Good Theme", "good-theme"),
            ("Café 蓝 2", "caf-2"),
            ("  --A  b--", "a-b"),
            ("***", "theme"),
        ] {
            assert_eq!(super::slug(name, &[]), slug, "{name:?}");
        }
        assert_eq!(placeholder("rgb(175,135,255)"), "#af87ff");
        assert_eq!(placeholder("ansi:red"), "ansi:red");
    }
}
