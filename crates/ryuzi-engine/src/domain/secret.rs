//! Secret-like text in a line the user typed: the comparator shows a command's arguments with it
//! replaced, and keeps a command line that holds it out of the prompt history
//! (fixtures/discovery/slash-args-row-120x40.json, history-line-as-typed-120x40.json). The
//! families and their lengths are a static reading of the comparator's masking; the fixture
//! measured Anthropic keys, a Bearer value, a GitHub token, an AWS key id, a key after 'key=' and
//! a short 'sk-' word that stays as typed.

//! Slash arguments and history also cover Slack and Square
//! (fixtures/discovery/slash-args-masking-and-history-120x40.json).
//! Exports additionally mask Facebook tokens and hide the entire webhook.

/// A rule that may match at a position of the text: where the match ends and what replaces it.
type Rule = fn(&[char], usize) -> Option<(usize, String)>;

/// The replacements, in the order the comparator applies them, each to the whole text.
const MASKS: [Rule; 14] = [
    slack_or_square,
    bearer,
    basic,
    anthropic_key,
    project_key,
    sk_key,
    aws_key,
    github_token,
    github_pat,
    gitlab_token,
    json_web_token,
    google_key,
    google_secret,
    stripe_key,
];

/// What counts as secret-like when deciding whether a line is kept: the same families, with
/// the comparator's stricter detection for Bearer and Basic values, 'sk-' keys and tokens that
/// start with 'eyJ'.
const DETECTIONS: [Rule; 14] = [
    slack_or_square,
    bearer_seen,
    basic_seen,
    sk_seen,
    anthropic_key,
    project_key,
    aws_key,
    github_token,
    github_pat,
    gitlab_token,
    google_key,
    google_secret,
    stripe_key,
    web_token_seen,
];

const EXPORT_MASKS: [Rule; 15] = [
    export_service,
    export_web_token,
    export_authorization,
    export_bearer,
    export_basic,
    anthropic_key,
    project_key,
    sk_key,
    aws_key,
    github_token,
    github_pat,
    gitlab_token,
    google_key,
    google_secret,
    stripe_key,
];

/// `text` with each secret-like span replaced by `<token>`, `Bearer <token>`, `Basic <token>` or
/// `<jwt>`, and Slack webhook paths replaced by `/<redacted>`.
pub fn masked(text: &str) -> String {
    MASKS
        .iter()
        .fold(text.to_owned(), |text, rule| replace_all(&text, *rule))
}

/// Byte ranges to hide when combining both sets of masks with other rules.
/// Unlike the ordered replacements, matches here can overlap one another.
pub fn masked_ranges(text: &str) -> Vec<std::ops::Range<usize>> {
    let (mut offsets, chars): (Vec<_>, Vec<_>) = text.char_indices().unzip();
    offsets.push(text.len());
    let mut ranges = Vec::new();
    for at in 0..chars.len() {
        for rule in MASKS.iter().chain(&EXPORT_MASKS) {
            let Some((end, replacement)) = rule(&chars, at) else {
                continue;
            };
            // A replacement can retain a delimiter, a scheme or a JWT prefix.
            // Bearer and Basic normalize the space before the value.
            let prefix = replacement
                .strip_suffix(TOKEN)
                .or_else(|| replacement.strip_suffix("<jwt>"))
                .unwrap_or_default();
            let mut start = at + prefix.chars().count();
            while start < end && space(chars[start]) {
                start += 1;
            }
            ranges.push(offsets[start]..offsets[end]);
        }
    }
    ranges
}

/// Masks the secret spans in an exported line without dropping the surrounding text.
pub fn exported(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < chars.len() {
        let found = EXPORT_MASKS.iter().find_map(|rule| rule(&chars, at));
        if let Some((end, replacement)) = found {
            out.push_str(&replacement);
            at = end;
        } else {
            out.push(chars[at]);
            at += 1;
        }
    }
    out
}

fn slack_or_square(chars: &[char], at: usize) -> Option<(usize, String)> {
    const PREFIXES: [&str; 8] = [
        "xoxb-", "xoxp-", "xoxa-", "xoxr-", "xoxs-", "xapp-", "sq0atp-", "sq0csp-",
    ];
    if let Some(prefix) = PREFIXES.iter().find(|prefix| starts(chars, at, prefix)) {
        let start = at + prefix.len();
        let length = run(chars, start, key);
        return (length >= 16).then(|| (start + length, TOKEN.into()));
    }
    for host in ["hooks.slack.com/services/", "hooks.slack-gov.com/services/"] {
        for scheme in ["https://", "http://", ""] {
            if starts(chars, at, scheme) && starts(chars, at + scheme.len(), host) {
                let start = at + scheme.len() + host.len();
                let length = run(chars, start, |c| key(c) || c == '/');
                return (length >= 16).then(|| {
                    let origin: String = chars[at..start - "/services/".len()].iter().collect();
                    (start + length, format!("{origin}/<redacted>"))
                });
            }
        }
    }
    None
}

fn export_service(chars: &[char], at: usize) -> Option<(usize, String)> {
    if let Some((end, _)) = slack_or_square(chars, at) {
        return Some((end, TOKEN.into()));
    }
    if starts(chars, at, "EAA") {
        let length = run(chars, at, alphanumeric);
        return (length >= 32).then(|| (at + length, TOKEN.into()));
    }
    None
}

/// A dotted identifier in prose can have the same segment lengths as a web token.
/// Require a Base64URL JSON object for its header. A dash may introduce the token.
fn export_web_token(chars: &[char], at: usize) -> Option<(usize, String)> {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};

    if !word_start(chars, at) || !(starts(chars, at, "ey") || starts(chars, at, "ew")) {
        return None;
    }
    let head = at + run(chars, at, key);
    if chars.get(head) != Some(&'.') {
        return web_token_seen(chars, at).map(|(end, _)| (end, TOKEN.into()));
    }
    let payload = run(chars, head + 1, key);
    if payload == 0 {
        return None;
    }
    let encoded: String = chars[at..head].iter().collect();
    let decoded = URL_SAFE_NO_PAD.decode(encoded).ok()?;
    if !serde_json::from_slice::<serde_json::Value>(&decoded)
        .ok()?
        .is_object()
    {
        return None;
    }
    let end = head + 1 + payload;
    if chars.get(end) == Some(&'.') {
        let signature = run(chars, end + 1, key);
        if signature > 0 {
            return Some((end + 1 + signature, "<jwt>".into()));
        }
    }
    Some((end, TOKEN.into()))
}

/// Authorization headers and JSON fields end at the line boundary.
fn export_authorization(chars: &[char], at: usize) -> Option<(usize, String)> {
    if at > 0 && key(chars[at - 1]) {
        return None;
    }
    let field = ["Authorization", "Proxy-Authorization"]
        .into_iter()
        .find(|field| starts_folded(chars, at, field))?;
    let spaces = |i| run(chars, i, |c| matches!(c, ' ' | '\t'));
    let quote = |i: usize| chars.get(i).copied().filter(|c| matches!(c, '"' | '\''));
    let mut pos = at + field.len();
    let quoted_field = quote(pos).is_some();
    pos += usize::from(quoted_field);
    pos += spaces(pos);
    if chars.get(pos) != Some(&':') {
        return None;
    }
    pos += 1;
    pos += spaces(pos);
    let value_quote = quote(pos);
    pos += usize::from(value_quote.is_some());
    pos += spaces(pos);
    // Digest parameters can contain spaces, commas and quoted fields. In prose no parameter
    // follows the word.
    let digest = pos + 6 + spaces(pos + 6);
    let parameter = digest + run(chars, digest, key);
    if starts_folded(chars, pos, "Digest")
        && spaces(pos + 6) > 0
        && parameter > digest
        && chars.get(parameter) == Some(&'=')
    {
        let value = digest;
        let delimiter = value_quote.or_else(|| {
            if quoted_field {
                None
            } else {
                at.checked_sub(1).and_then(quote)
            }
        });
        let mut end = value;
        let mut escaped = false;
        while let Some(&c) = chars.get(end) {
            if matches!(c, '\r' | '\n') || !escaped && Some(c) == delimiter {
                break;
            }
            escaped = !escaped && c == '\\';
            end += 1;
        }
        return (end > value).then(|| (end, scheme_replacement(chars, at, value)));
    }
    for scheme in ["Bearer", "Basic", "Token"] {
        if starts_folded(chars, pos, scheme) {
            let after = pos + scheme.len();
            if spaces(after) > 0 {
                let value = after + spaces(after);
                let (units, end) = bearer_units(chars, value, true);
                return (units > 0).then(|| (end, scheme_replacement(chars, at, value)));
            } else if !chars.get(after).is_some_and(|c| bearer_char(*c)) {
                return None;
            }
            break;
        }
    }
    // A word after the colon may be prose. Without one of those schemes, mask a value shaped
    // like a credential: the first word, or the one after another scheme's name.
    let (units, end) = bearer_units(chars, pos, true);
    let next = end + spaces(end);
    let value = if credential_shaped(chars, pos) {
        pos
    } else if units > 0 && next > end && credential_shaped(chars, next) {
        next
    } else {
        return None;
    };
    let (_, end) = bearer_units(chars, value, true);
    Some((end, scheme_replacement(chars, at, value)))
}

/// Whether the Bearer value units at `at` look like a credential, not like a word: eight or
/// more with a digit or '=' among them, or a start with 'eyJ'.
fn credential_shaped(chars: &[char], at: usize) -> bool {
    let (units, end) = bearer_units(chars, at, true);
    let mixed = chars[at..end]
        .iter()
        .any(|c| c.is_ascii_digit() || *c == '=');
    units >= 8 && mixed || starts(chars, at, "eyJ")
}

fn scheme_replacement(chars: &[char], at: usize, value: usize) -> String {
    let mut lead: String = chars[at..value].iter().collect();
    lead.push_str(TOKEN);
    lead
}

/// A Bearer value outside an authorization field: eight units or more, the length the
/// comparator masks, that hold what its detection asks for. A word after 'bearer' in prose
/// holds neither a digit nor '='.
fn export_bearer(chars: &[char], at: usize) -> Option<(usize, String)> {
    let value = bearer_value(chars, at, 512)?;
    if chars[at..value].contains(&'\n') {
        return None;
    }
    let end = bearer_credential(chars, at, 8)?;
    Some((end, scheme_replacement(chars, at, value)))
}

/// A Basic value outside an authorization field: eight or more characters that are the Base64
/// of a user name, ':' and a password. A word after 'basic' in prose does not decode to that.
fn export_basic(chars: &[char], at: usize) -> Option<(usize, String)> {
    use base64::{engine::general_purpose::STANDARD_NO_PAD, Engine};

    if !(starts_folded(chars, at, "basic") && word_start(chars, at)) {
        return None;
    }
    let value = at + 5 + run(chars, at + 5, |c| matches!(c, ' ' | '\t'));
    let length = run(chars, value, basic_char);
    if value == at + 5 || length < 8 {
        return None;
    }
    let encoded: String = chars[value..value + length].iter().collect();
    let decoded = STANDARD_NO_PAD.decode(encoded.trim_end_matches('=')).ok()?;
    std::str::from_utf8(&decoded)
        .ok()?
        .contains(':')
        .then(|| (value + length, scheme_replacement(chars, at, value)))
}

/// Whether `text` holds secret-like text.
pub fn holds(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    (0..chars.len()).any(|at| DETECTIONS.iter().any(|rule| rule(&chars, at).is_some()))
}

/// `text` with every match of `rule` replaced, scanning from the start and going on after each
/// match.
fn replace_all(text: &str, rule: Rule) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < chars.len() {
        match rule(&chars, at) {
            Some((end, replacement)) if end > at => {
                out.push_str(&replacement);
                at = end;
            }
            _ => {
                out.push(chars[at]);
                at += 1;
            }
        }
    }
    out
}

const TOKEN: &str = "<token>";

/// A letter, digit or '_': what a word start is measured against.
fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// A character of a key: a letter, a digit, '_' or '-'.
fn key(c: char) -> bool {
    word(c) || c == '-'
}

fn alphanumeric(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

/// A character of a Bearer value.
fn bearer_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "._~+/=-".contains(c)
}

/// A character of a Basic value.
fn basic_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "+/=".contains(c)
}

/// White space as JavaScript's regular expressions read it.
fn space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

/// Whether a word starts at `at`, which holds a word character.
fn word_start(chars: &[char], at: usize) -> bool {
    at == 0 || !word(chars[at - 1])
}

/// Whether `prefix` starts at `at`, compared with `same`.
fn starts_with(chars: &[char], at: usize, prefix: &str, same: fn(&char, &char) -> bool) -> bool {
    let length = prefix.chars().count();
    chars
        .get(at..at + length)
        .is_some_and(|found| found.iter().zip(prefix.chars()).all(|(c, p)| same(c, &p)))
}

fn starts(chars: &[char], at: usize, prefix: &str) -> bool {
    starts_with(chars, at, prefix, char::eq)
}

/// `starts`, ignoring the case of ASCII letters.
fn starts_folded(chars: &[char], at: usize, prefix: &str) -> bool {
    starts_with(chars, at, prefix, char::eq_ignore_ascii_case)
}

/// How many characters from `at` on satisfy `keep`.
fn run(chars: &[char], at: usize, keep: fn(char) -> bool) -> usize {
    chars
        .get(at..)
        .map_or(0, |rest| rest.iter().take_while(|c| keep(**c)).count())
}

/// Whether a digit comes within the first 65 characters from `at` that satisfy `keep`.
fn digit_within(chars: &[char], at: usize, keep: fn(char) -> bool) -> bool {
    chars.get(at..).is_some_and(|rest| {
        rest.iter()
            .take(65)
            .take_while(|c| keep(**c))
            .any(char::is_ascii_digit)
    })
}

/// The length of the Bearer value unit at `at`: a value character, or '%' and two hex digits
/// (but '%20' when `encoded_space` is false); `None` when none starts there.
fn bearer_unit(chars: &[char], at: usize, encoded_space: bool) -> Option<usize> {
    match chars.get(at)? {
        c if bearer_char(*c) => Some(1),
        '%' => {
            let hex = chars.get(at + 1..at + 3)?;
            (hex.iter().all(char::is_ascii_hexdigit) && (encoded_space || *hex != ['2', '0']))
                .then_some(3)
        }
        _ => None,
    }
}

/// The units of a Bearer value from `at`: their number and where they end.
fn bearer_units(chars: &[char], at: usize, encoded_space: bool) -> (usize, usize) {
    let (mut count, mut end) = (0, at);
    while let Some(length) = bearer_unit(chars, end, encoded_space) {
        count += 1;
        end += length;
    }
    (count, end)
}

/// Where the value after 'Bearer' and white space starts, when `at` starts the word 'Bearer'.
fn bearer_value(chars: &[char], at: usize, most_space: usize) -> Option<usize> {
    if !(starts_folded(chars, at, "bearer") && word_start(chars, at)) {
        return None;
    }
    let spaces = run(chars, at + 6, space);
    let value = at + 6 + spaces;
    (spaces > 0 && spaces <= most_space && chars.get(value).is_some_and(|c| bearer_char(*c)))
        .then_some(value)
}

/// 'Bearer', white space and a value of eight units or more.
fn bearer(chars: &[char], at: usize) -> Option<(usize, String)> {
    let value = bearer_value(chars, at, usize::MAX)?;
    let (units, end) = bearer_units(chars, value, true);
    (units >= 8).then(|| (end, "Bearer <token>".into()))
}

/// A Bearer value as detection reads it: sixteen units or more, and a digit or '=' among the
/// first 65 or a value that starts with 'eyJ'.
fn bearer_seen(chars: &[char], at: usize) -> Option<(usize, String)> {
    bearer_credential(chars, at, 16).map(|end| (end, String::new()))
}

/// Where a Bearer value of `least` units or more ends, when it holds a digit or '=' among its
/// first 65 units or starts with 'eyJ'.
fn bearer_credential(chars: &[char], at: usize, least: usize) -> Option<usize> {
    let value = bearer_value(chars, at, 512)?;
    let (units, end) = bearer_units(chars, value, false);
    if units < least {
        return None;
    }
    // A digit or '=' that starts one of the first 65 units.
    let mut position = value;
    for _ in 0..=64 {
        if chars
            .get(position)
            .is_some_and(|c| c.is_ascii_digit() || *c == '=')
        {
            return Some(end);
        }
        match bearer_unit(chars, position, false) {
            Some(length) => position += length,
            None => break,
        }
    }
    starts_folded(chars, value, "eyj").then_some(end)
}

/// Where a Basic value starts after ':', white space, 'Basic' and white space, and the text
/// before 'Basic'.
fn basic_value(chars: &[char], at: usize, most_space: usize) -> Option<(usize, String)> {
    if chars.get(at) != Some(&':') {
        return None;
    }
    let before = run(chars, at + 1, space);
    let scheme = at + 1 + before;
    if before > most_space || !starts_folded(chars, scheme, "basic") {
        return None;
    }
    let after = run(chars, scheme + 5, space);
    let lead: String = chars[at..scheme].iter().collect();
    (after > 0 && after <= most_space).then_some((scheme + 5 + after, lead))
}

/// ':', white space, 'Basic', white space and eight or more value characters.
fn basic(chars: &[char], at: usize) -> Option<(usize, String)> {
    let (value, lead) = basic_value(chars, at, usize::MAX)?;
    let length = run(chars, value, basic_char);
    (length >= 8).then(|| (value + length, format!("{lead}Basic <token>")))
}

/// A Basic value as detection reads it: sixteen characters or more, a digit or '=' among the
/// first 65.
fn basic_seen(chars: &[char], at: usize) -> Option<(usize, String)> {
    let (value, _) = basic_value(chars, at, 512)?;
    let length = run(chars, value, basic_char);
    let seen = chars[value..value + length.min(65)]
        .iter()
        .any(|c| c.is_ascii_digit() || *c == '=');
    (length >= 16 && seen).then(|| (value + length, String::new()))
}

/// Whether eight or more letters and digits in a row start within the first 65 key characters
/// from `at`, holding a digit and a letter among their first 65.
fn embedded(chars: &[char], at: usize, least: usize) -> bool {
    let keys = run(chars, at, key);
    (0..=64.min(keys)).any(|offset| {
        let start = at + offset;
        let letters = run(chars, start, alphanumeric);
        let window = &chars[start..start + letters.min(65)];
        letters >= least
            && window.iter().any(char::is_ascii_digit)
            && window.iter().any(char::is_ascii_alphabetic)
    })
}

/// `prefix` and at least `least` key characters, after a word start, or anywhere when they
/// hold `least` letters and digits in a row with a digit and a letter.
fn prefixed_key(chars: &[char], at: usize, prefix: &str, least: usize) -> Option<usize> {
    if !starts(chars, at, prefix) {
        return None;
    }
    let body = at + prefix.chars().count();
    let length = run(chars, body, key);
    (length >= least && (word_start(chars, at) || embedded(chars, body, least)))
        .then_some(body + length)
}

/// An Anthropic key: 'sk-ant-' and eight or more key characters.
fn anthropic_key(chars: &[char], at: usize) -> Option<(usize, String)> {
    prefixed_key(chars, at, "sk-ant-", 8).map(|end| (end, TOKEN.into()))
}

/// A project, service-account or admin key: 'sk-proj-', 'sk-svcacct-' or 'sk-admin-' and twenty
/// or more key characters.
fn project_key(chars: &[char], at: usize) -> Option<(usize, String)> {
    ["sk-proj-", "sk-svcacct-", "sk-admin-"]
        .iter()
        .find_map(|prefix| prefixed_key(chars, at, prefix, 20))
        .map(|end| (end, TOKEN.into()))
}

/// Another 'sk-' key after a word start: twenty or more key characters.
fn sk_key(chars: &[char], at: usize) -> Option<(usize, String)> {
    if !starts(chars, at, "sk-") || !word_start(chars, at) {
        return None;
    }
    let length = run(chars, at + 3, key);
    (length >= 20).then(|| (at + 3 + length, TOKEN.into()))
}

/// An 'sk-' key as detection reads it: twenty key characters and a digit among the first 65.
fn sk_seen(chars: &[char], at: usize) -> Option<(usize, String)> {
    let found = starts(chars, at, "sk-")
        && word_start(chars, at)
        && run(chars, at + 3, key) >= 20
        && digit_within(chars, at + 3, key);
    found.then(|| (at + 3, String::new()))
}

/// The end of a token that starts at `at`, has `length` characters satisfying `keep` after
/// `prefix`, and is not followed by such a character, '+' or '='.
fn exact_token(
    chars: &[char],
    at: usize,
    prefix: &str,
    length: usize,
    keep: fn(char) -> bool,
) -> Option<usize> {
    if !starts(chars, at, prefix) {
        return None;
    }
    let body = at + prefix.chars().count();
    let end = body + length;
    let whole = run(chars, body, keep) >= length;
    let alone = !chars
        .get(end)
        .is_some_and(|c| key(*c) || *c == '+' || *c == '=');
    (whole && alone).then_some(end)
}

/// A token that may not follow a character satisfying `glued`: at the start, or after any other
/// character, which stays.
fn after_boundary(
    chars: &[char],
    at: usize,
    glued: fn(char) -> bool,
    token: impl Fn(usize) -> Option<usize>,
) -> Option<(usize, String)> {
    if at == 0 {
        if let Some(end) = token(0) {
            return Some((end, TOKEN.into()));
        }
    }
    let lead = *chars.get(at)?;
    if glued(lead) {
        return None;
    }
    token(at + 1).map(|end| (end, format!("{lead}{TOKEN}")))
}

/// An AWS key id: one of its prefixes and sixteen capitals or digits, alone.
fn aws_key(chars: &[char], at: usize) -> Option<(usize, String)> {
    let id = |start: usize| {
        let prefixed = ["AKIA", "ASIA", "ABIA", "ACCA"]
            .iter()
            .any(|prefix| starts(chars, start, prefix))
            || (starts(chars, start, "A3T")
                && chars
                    .get(start + 3)
                    .is_some_and(|c| c.is_ascii_uppercase() || c.is_ascii_digit()));
        let body = chars.get(start + 4..start + 20)?;
        let capital = |c: &char| c.is_ascii_uppercase() || c.is_ascii_digit();
        let alone = !chars
            .get(start + 20)
            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '+' || *c == '=');
        (prefixed && body.iter().all(capital) && alone).then_some(start + 20)
    };
    after_boundary(chars, at, |c| c.is_ascii_alphanumeric() || c == '+', id)
}

/// A GitHub token: 'gh' and one of 'o', 'p', 'u', 's' or 'r', '_', and twenty or more letters and
/// digits, after a word start or holding a digit among their first 65.
fn github_token(chars: &[char], at: usize) -> Option<(usize, String)> {
    let kind = chars.get(at + 2)?;
    if !(starts(chars, at, "gh") && "opusr".contains(*kind) && chars.get(at + 3) == Some(&'_')) {
        return None;
    }
    let length = run(chars, at + 4, alphanumeric);
    let found =
        length >= 20 && (word_start(chars, at) || digit_within(chars, at + 4, alphanumeric));
    found.then(|| (at + 4 + length, TOKEN.into()))
}

/// A fine-grained GitHub token: 'github_pat_' and 82 or more word characters.
fn github_pat(chars: &[char], at: usize) -> Option<(usize, String)> {
    if !starts(chars, at, "github_pat_") {
        return None;
    }
    let length = run(chars, at + 11, word);
    (length >= 82).then(|| (at + 11 + length, TOKEN.into()))
}

/// A GitLab token: one of its prefixes and twenty or more of its characters, after a word start
/// or holding a digit among their first 65, and an optional '.' and nine more.
fn gitlab_token(chars: &[char], at: usize) -> Option<(usize, String)> {
    const PREFIXES: [&str; 11] = [
        "glpat-", "gldt-", "glrt-", "glft-", "glsoat-", "gloas-", "glagent-", "glptt-", "glcbt-",
        "glimt-", "glffct-",
    ];
    fn part(c: char) -> bool {
        key(c) || c == '='
    }
    let prefix = PREFIXES.iter().find(|prefix| starts(chars, at, prefix))?;
    let body = at + prefix.len();
    let length = run(chars, body, part);
    if length < 20 || !(word_start(chars, at) || digit_within(chars, body, part)) {
        return None;
    }
    let mut end = body + length;
    let suffix = chars.get(end + 1..end + 10);
    if chars.get(end) == Some(&'.')
        && suffix.is_some_and(|rest| {
            rest.iter()
                .all(|c| c.is_ascii_digit() || c.is_ascii_lowercase())
        })
    {
        end += 10;
    }
    Some((end, TOKEN.into()))
}

/// The end of a JSON web token's three parts from `at`: 'ey' and ten or more key characters,
/// '.', ten or more, '.', ten or more.
fn web_token_parts(chars: &[char], at: usize) -> Option<usize> {
    if !starts(chars, at, "ey") {
        return None;
    }
    let mut end = at + 2;
    for index in 0..3 {
        if index > 0 {
            if chars.get(end) != Some(&'.') {
                return None;
            }
            end += 1;
        }
        let length = run(chars, end, key);
        if length < 10 {
            return None;
        }
        end += length;
    }
    Some(end)
}

/// A JSON web token not glued to a key character before it, keeping a prefix that ends in '-'.
fn json_web_token(chars: &[char], at: usize) -> Option<(usize, String)> {
    if at > 0 && key(chars[at - 1]) {
        return None;
    }
    let keys = run(chars, at, key);
    let starts_after_dash = (at..at + keys).filter(|index| chars[*index] == '-');
    std::iter::once(at)
        .chain(starts_after_dash.map(|dash| dash + 1))
        .find_map(|start| {
            web_token_parts(chars, start).map(|end| {
                let prefix: String = chars[at..start].iter().collect();
                (end, format!("{prefix}<jwt>"))
            })
        })
}

/// A token that starts with 'eyJ' after a word start, as detection reads it: 256 key characters,
/// or eight or more, '.' and ten more.
fn web_token_seen(chars: &[char], at: usize) -> Option<(usize, String)> {
    if !(starts(chars, at, "eyJ") && word_start(chars, at)) {
        return None;
    }
    let length = run(chars, at + 3, key);
    let dotted = (8..=2048).contains(&length)
        && chars.get(at + 3 + length) == Some(&'.')
        && run(chars, at + 4 + length, key) >= 10;
    (length >= 256 || dotted).then(|| (at + 3 + length, String::new()))
}

/// A Google API key: 'AIza' and 35 key characters, alone.
fn google_key(chars: &[char], at: usize) -> Option<(usize, String)> {
    after_boundary(
        chars,
        at,
        |c| key(c) || c == '+',
        |start| exact_token(chars, start, "AIza", 35, key),
    )
}

/// A Google OAuth client secret: 'GOCSPX-' and 28 key characters, alone.
fn google_secret(chars: &[char], at: usize) -> Option<(usize, String)> {
    after_boundary(
        chars,
        at,
        |c| key(c) || c == '+',
        |start| exact_token(chars, start, "GOCSPX-", 28, key),
    )
}

/// A live, test or prod secret or restricted key: 's' or 'r', 'k_', the mode, '_', and 24 or
/// more letters and digits holding a digit among their first 65, alone.
fn stripe_key(chars: &[char], at: usize) -> Option<(usize, String)> {
    let token = |start: usize| {
        let kind = chars.get(start)?;
        if !("sr".contains(*kind) && starts(chars, start + 1, "k_")) {
            return None;
        }
        let mode = ["live_", "test_", "prod_"]
            .iter()
            .find(|mode| starts(chars, start + 3, mode))?;
        let body = start + 3 + mode.len();
        let length = run(chars, body, alphanumeric);
        let end = body + length;
        let alone = !chars
            .get(end)
            .is_some_and(|c| key(*c) || *c == '+' || *c == '=');
        (length >= 24 && digit_within(chars, body, alphanumeric) && alone).then_some(end)
    };
    after_boundary(chars, at, |c| key(c) || c == '+', token)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The fixture's invented values, written in two parts as it writes them.
    fn anthropic() -> String {
        ["sk-ant-", "PROBE0FAKE0TOKEN0000"].concat()
    }
    fn github() -> String {
        ["ghp_", "PROBE0FAKE0TOKEN0000000000"].concat()
    }
    fn aws() -> String {
        ["AKIA", "PROBEFAKE0000000"].concat()
    }
    const BEARER: &str = "PROBE0FAKE0TOKEN00";

    #[test]
    fn the_measured_secrets_are_replaced_and_a_short_key_is_not() {
        // slash-args-row-120x40.json, launches 6 and 7.
        assert_eq!(masked(&anthropic()), "<token>");
        assert_eq!(masked(&format!("Bearer {BEARER}")), "Bearer <token>");
        assert_eq!(masked(&github()), "<token>");
        assert_eq!(masked(&aws()), "<token>");
        assert_eq!(
            masked(&format!("key={} rest", anthropic())),
            "key=<token> rest"
        );
        assert_eq!(masked("sk-short"), "sk-short");
        assert_eq!(masked("a  b"), "a  b");
        for secret in [anthropic(), format!("Bearer {BEARER}"), github(), aws()] {
            assert!(holds(&secret), "{secret}");
        }
        assert!(holds(&format!("key={} rest", anthropic())));
        assert!(!holds("sk-short"));
        assert!(!holds("word01 word02"));
    }

    #[test]
    fn keys_need_their_length_and_a_word_start() {
        // An 'sk-' key needs 20 characters after the dash; an Anthropic key 8 after 'sk-ant-'.
        let twenty = "abcdefghij0123456789";
        assert_eq!(masked(&format!("sk-{twenty}")), "<token>");
        assert_eq!(
            masked(&format!("sk-{}", &twenty[..19])),
            format!("sk-{}", &twenty[..19])
        );
        assert_eq!(masked("sk-ant-abcd1234"), "<token>");
        assert_eq!(masked("sk-ant-abc1234"), "sk-ant-abc1234");
        // Inside a word, an 'sk-' key is not replaced; an Anthropic key is, when it holds eight
        // letters or digits in a row, a digit and a letter.
        assert_eq!(masked(&format!("xsk-{twenty}")), format!("xsk-{twenty}"));
        assert_eq!(masked("xsk-ant-abcd1234"), "x<token>");
        assert_eq!(masked("xsk-ant-abcdefgh"), "xsk-ant-abcdefgh");
        // A detected 'sk-' key also needs a digit within its first 65 characters.
        assert!(holds(&format!("sk-{twenty}")));
        assert!(!holds(&format!("sk-{}", "a".repeat(30))));
        assert_eq!(masked(&format!("sk-{}", "a".repeat(30))), "<token>");
    }

    #[test]
    fn bearer_and_basic_values_keep_their_scheme() {
        assert_eq!(masked("Bearer abcdefgh"), "Bearer <token>");
        assert_eq!(masked("bearer   abc%2Fdefgh rest"), "Bearer <token> rest");
        assert_eq!(masked("Bearer abcdefg"), "Bearer abcdefg");
        assert_eq!(
            masked("Authorization: Basic dXNlcjpwYXNz"),
            "Authorization: Basic <token>"
        );
        assert_eq!(masked("Basic dXNlcjpwYXNz"), "Basic dXNlcjpwYXNz");
        // Detection asks for sixteen characters and a digit or '=' among the first 65, or a
        // value that starts with 'eyJ'.
        assert!(holds("Bearer abcdefgh12345678"));
        assert!(!holds("Bearer abcdefgh"));
        assert!(!holds("Bearer abcdefghijklmnopqrstuvwxyz"));
        assert!(holds("Bearer eyJhbGciOiJIUzI1"));
        assert!(holds("x: Basic dXNlcjpwYXNzd29yZA=="));
        assert!(!holds("x: Basic dXNlcjpwYXNz"));
    }

    #[test]
    fn token_families_of_other_services() {
        // AWS key ids are exactly twenty capitals and digits.
        assert_eq!(masked(&format!("id={}", aws())), "id=<token>");
        assert_eq!(masked(&format!("{}X", aws())), format!("{}X", aws()));
        assert_eq!(masked("ASIAABCDEFGHIJKLMNOP"), "<token>");
        // GitHub, GitLab, Google and Stripe.
        assert_eq!(masked(&format!("x{}", github())), "x<token>");
        assert_eq!(masked(&format!("github_pat_{}", "a".repeat(82))), "<token>");
        assert_eq!(masked(&format!("glpat-{}", "a1".repeat(10))), "<token>");
        assert_eq!(
            masked(&format!("glpat-{}.abcdefghi", "a1".repeat(10))),
            "<token>"
        );
        assert_eq!(masked(&format!(" AIza{}", "a".repeat(35))), " <token>");
        assert_eq!(
            masked(&format!("AIza{}", "a".repeat(36))),
            format!("AIza{}", "a".repeat(36))
        );
        assert_eq!(masked(&format!("GOCSPX-{}", "a".repeat(28))), "<token>");
        assert_eq!(masked(&format!("sk_live_{}1", "a".repeat(23))), "<token>");
        assert_eq!(
            masked(&format!("sk_live_{}", "a".repeat(24))),
            format!("sk_live_{}", "a".repeat(24))
        );
        for text in [
            format!("x{}", github()),
            format!("glpat-{}", "a1".repeat(10)),
            format!("AIza{}", "a".repeat(35)),
            format!("sk_test_{}1", "a".repeat(23)),
        ] {
            assert!(holds(&text), "{text}");
        }
    }

    #[test]
    fn a_json_web_token_keeps_a_prefix_before_a_dash() {
        let jwt = format!("ey{}.{}.{}", "a".repeat(10), "b".repeat(10), "c".repeat(10));
        assert_eq!(masked(&jwt), "<jwt>");
        assert_eq!(masked(&format!("id-{jwt} done")), "id-<jwt> done");
        assert_eq!(masked(&format!("x{jwt}")), format!("x{jwt}"));
        assert!(holds(&format!("eyJ{}.{}", "a".repeat(8), "b".repeat(10))));
        assert!(!holds(&format!("eyJ{}", "a".repeat(20))));
    }
}
