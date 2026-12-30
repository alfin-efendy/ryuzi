//! Process-local recognition of credentials for journal text and exports (ADR 0054).

use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::ops::Range;
use std::sync::{Arc, RwLock};

use serde_json::Value;

use super::Credential;

const BASE: u64 = 257;
const MIN_INLINE_LENGTH: usize = 16;
const TOKEN: &str = "<token>";

/// Clones share updates made when a Provider adapter rotates its credential. The mask keeps
/// fingerprints only, including after an account switch or logout.
#[derive(Default, Clone)]
pub struct CredentialMask(Arc<RwLock<Fingerprints>>);

#[derive(Default)]
struct Fingerprints {
    check: RandomState,
    groups: Vec<Group>,
}

struct Group {
    len: usize,
    leading: u64,
    hashes: HashMap<u64, Vec<u64>>,
}

impl CredentialMask {
    pub(super) fn include(&self, provider: &str, key: &Credential) {
        if provider == "opencode-free" {
            return;
        }
        let grant = key.authorization.as_deref();
        let secrets = [
            Some(key.secret()),
            grant.and_then(|value| value["access_token"].as_str()),
            grant.and_then(|value| value["refresh_token"].as_str()),
        ];
        let mut mask = self.0.write().unwrap_or_else(|error| error.into_inner());
        for secret in secrets.into_iter().flatten().filter(|s| !s.is_empty()) {
            mask.insert(secret);
        }
    }

    /// A mask that knows `secret`, for the tests of what a record keeps.
    #[cfg(test)]
    pub(crate) fn knowing(secret: &str) -> CredentialMask {
        let mask = CredentialMask::default();
        mask.0
            .write()
            .unwrap_or_else(|error| error.into_inner())
            .insert(secret);
        mask
    }

    pub fn redact(&self, text: &str) -> String {
        self.redact_with_field(None, text)
    }

    pub(crate) fn redact_field(&self, field: &str, text: &str) -> String {
        self.redact_with_field(Some(field), text)
    }

    /// Redacts each text in `value`, which is the value of `field`, if of any.
    pub fn redact_json(&self, field: Option<&str>, value: &mut Value) {
        match value {
            Value::String(text) => {
                *text = match field {
                    Some(field) => self.redact_field(field, text),
                    None => self.redact(text),
                };
            }
            Value::Array(items) => {
                (items.iter_mut()).for_each(|value| self.redact_json(field, value));
            }
            Value::Object(fields) => {
                (fields.iter_mut()).for_each(|(field, value)| self.redact_json(Some(field), value));
            }
            _ => {}
        }
    }

    fn redact_with_field(&self, field: Option<&str>, text: &str) -> String {
        let mask = self.0.read().unwrap_or_else(|error| error.into_inner());
        let mut matches = Vec::new();
        for group in &mask.groups {
            group.matches(text, &mask.check, field, &mut matches);
        }
        drop(mask);
        if matches.is_empty() {
            return text.to_owned();
        }
        matches.sort_unstable_by_key(|span| span.start);
        let mut out = String::with_capacity(text.len());
        let mut end = 0;
        for span in matches {
            if span.start >= end {
                out.push_str(&text[end..span.start]);
                out.push_str(TOKEN);
            }
            end = end.max(span.end);
        }
        out.push_str(&text[end..]);
        out
    }
}

impl Fingerprints {
    fn insert(&mut self, secret: &str) {
        let len = secret.len();
        let check = self.check.hash_one(secret);
        let index = match self.groups.iter().position(|group| group.len == len) {
            Some(index) => index,
            None => {
                self.groups.push(Group {
                    len,
                    leading: (1..len).fold(1u64, |power, _| power.wrapping_mul(BASE)),
                    hashes: HashMap::new(),
                });
                self.groups.len() - 1
            }
        };
        let checks = self.groups[index]
            .hashes
            .entry(hash(secret.as_bytes()))
            .or_default();
        if !checks.contains(&check) {
            checks.push(check);
        }
    }
}

impl Group {
    fn matches(
        &self,
        text: &str,
        check: &RandomState,
        field: Option<&str>,
        matches: &mut Vec<Range<usize>>,
    ) {
        let named = field.is_some_and(credential_field);
        let authorization = field.is_some_and(authorization_field);
        let bytes = text.as_bytes();
        let Some(first) = bytes.get(..self.len) else {
            return;
        };
        let mut rolling = hash(first);
        // Slide the window once per length. Check a candidate with the independent keyed
        // hash before redacting it.
        for at in 0..=bytes.len() - self.len {
            let end = at + self.len;
            if let Some(checks) = self.hashes.get(&rolling) {
                if let Some(candidate) = text.get(at..end) {
                    if (self.len >= MIN_INLINE_LENGTH
                        || named && at == 0 && end == bytes.len()
                        || credential_value(text, at, end, authorization))
                        && checks.contains(&check.hash_one(candidate))
                    {
                        matches.push(at..end);
                    }
                }
            }
            let Some(&next) = bytes.get(end) else { break };
            rolling = rolling
                .wrapping_sub(u64::from(bytes[at]).wrapping_mul(self.leading))
                .wrapping_mul(BASE)
                .wrapping_add(u64::from(next));
        }
    }
}

fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0u64, |hash, byte| {
        hash.wrapping_mul(BASE).wrapping_add(u64::from(*byte))
    })
}

fn credential_field(field: &str) -> bool {
    let field = field.to_ascii_lowercase();
    matches!(
        field.as_str(),
        "authorization"
            | "proxy-authorization"
            | "api_key"
            | "apikey"
            | "api-key"
            | "x-api-key"
            | "token"
            | "auth_token"
            | "authtoken"
            | "auth-token"
            | "access_token"
            | "accesstoken"
            | "access-token"
            | "refresh_token"
            | "refreshtoken"
            | "refresh-token"
            | "password"
    ) || field.ends_with("_api_key")
}

fn without_quote(prefix: &str) -> (&str, Option<char>) {
    let quote = prefix.chars().next_back().filter(|c| "\"'`".contains(*c));
    (
        quote.map_or(prefix, |c| &prefix[..prefix.len() - c.len_utf8()]),
        quote,
    )
}

fn preceding_word(prefix: &str) -> (&str, &str) {
    let before = prefix.trim_end_matches(|c: char| c.is_ascii_alphanumeric() || "-_".contains(c));
    (before, &prefix[before.len()..])
}

fn assigned_field(prefix: &str) -> Option<(&str, &str)> {
    let field = prefix
        .strip_suffix(['=', ':'])?
        .trim_end_matches([' ', '\t']);
    Some(preceding_word(without_quote(field).0))
}

fn authorization_field(field: &str) -> bool {
    field.eq_ignore_ascii_case("authorization") || field.eq_ignore_ascii_case("proxy-authorization")
}

fn value_ends(suffix: &str, quote: Option<char>) -> bool {
    if let Some(quote) = quote {
        return suffix.starts_with(quote);
    }
    // Final punctuation can end an example. Within a value, dots and slashes can be literal.
    let suffix = suffix.strip_prefix(['.', '/']).unwrap_or(suffix);
    suffix.is_empty()
        || suffix.starts_with(|c: char| c.is_whitespace() || "\"'`,;)]}&#".contains(c))
}

fn curl_user(prefix: &str) -> Option<&str> {
    let user = prefix.strip_suffix(':')?;
    let (command, user) = user.rsplit_once(char::is_whitespace)?;
    let (command, flag) = command.trim_end().rsplit_once(char::is_whitespace)?;
    if !matches!(flag, "-u" | "--user") {
        return None;
    }
    let executable = command
        .rsplit(['\n', ';', '|', '&', '`'])
        .next()?
        .split_whitespace()
        .next()?;
    matches!(executable, "curl" | "curl.exe").then_some(user)
}

/// Short values must fill a named credential field, flag, or authorization value.
fn credential_value(text: &str, at: usize, end: usize, authorization: bool) -> bool {
    let prefix = &text[..at];
    let suffix = &text[end..];
    if let Some(user) = curl_user(prefix) {
        let quote = user.chars().next().filter(|c| "\"'".contains(*c));
        return value_ends(suffix, quote);
    }

    let (prefix, quote) = without_quote(prefix);
    let lead = prefix.trim_end_matches([' ', '\t']);
    if let Some((before, field)) = assigned_field(lead) {
        let named = credential_field(field.strip_prefix("--").unwrap_or(field));
        let query_key = lead.ends_with('=')
            && field.eq_ignore_ascii_case("key")
            && before.ends_with(['?', '&'])
            && !before.ends_with("&&");
        if named || query_key {
            return value_ends(suffix, quote);
        }
    }
    if lead.len() == prefix.len() {
        return false;
    }

    let (before, word) = preceding_word(lead);
    if let Some(flag) = word.strip_prefix("--") {
        return credential_field(flag) && value_ends(suffix, quote);
    }
    let bearer = word.eq_ignore_ascii_case("bearer");
    if !bearer && !word.eq_ignore_ascii_case("basic") && !word.eq_ignore_ascii_case("token") {
        return false;
    }

    let (header, scheme_quote) = without_quote(before.trim_end_matches([' ', '\t']));
    // A scheme assigned to any field is a header or a variable: 'X-Auth: Bearer K'.
    if authorization && before.trim().is_empty()
        || assigned_field(header.trim_end_matches([' ', '\t'])).is_some()
    {
        return value_ends(suffix, scheme_quote.or(quote));
    }
    // A bare scheme can stand on its own line in an example. In a sentence it may be prose.
    bearer
        && before
            .rsplit('\n')
            .next()
            .is_some_and(|line| line.trim().is_empty())
        && matches!(
            suffix.split('\n').next().unwrap_or_default().trim_end(),
            "" | "." | "/"
        )
}
