//! Process-local recognition of credentials for journal text and exports (ADR 0054).

use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::ops::Range;
use std::sync::{Arc, RwLock};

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

    pub fn redact(&self, text: &str) -> String {
        self.redact_with_field(None, text)
    }

    pub(crate) fn redact_field(&self, field: &str, text: &str) -> String {
        self.redact_with_field(Some(field), text)
    }

    fn redact_with_field(&self, field: Option<&str>, text: &str) -> String {
        let mask = self.0.read().unwrap_or_else(|error| error.into_inner());
        let mut matches = Vec::new();
        let named = field.is_some_and(credential_field);
        for group in &mask.groups {
            group.matches(text, &mask.check, named, &mut matches);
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
        named: bool,
        matches: &mut Vec<Range<usize>>,
    ) {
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
                        || credential_value(text, at, end))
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
            | "api_key"
            | "apikey"
            | "api-key"
            | "x-api-key"
            | "access_token"
            | "accesstoken"
            | "refresh_token"
            | "refreshtoken"
    ) || field.ends_with("_api_key")
}

/// A short configured value is only a match as the value of a named credential field or an
/// authorization scheme. An identifier or a fragment of a longer value is ordinary text.
fn credential_value(text: &str, at: usize, end: usize) -> bool {
    if !text[end..].starts_with(|c: char| c.is_whitespace() || "\"',;)]}&#".contains(c))
        && end != text.len()
    {
        return false;
    }
    let prefix = text[..at].trim_end_matches([' ', '\t']);
    if prefix.len() != at {
        let scheme = prefix.rsplit(|c: char| !c.is_ascii_alphabetic()).next();
        if let Some(scheme) = scheme {
            if scheme.eq_ignore_ascii_case("bearer") {
                return true;
            }
            if scheme.eq_ignore_ascii_case("basic") {
                return prefix[..prefix.len() - scheme.len()]
                    .trim_end()
                    .strip_suffix(':')
                    .is_some_and(|name| {
                        name.trim_end()
                            .rsplit(char::is_whitespace)
                            .next()
                            .is_some_and(|s| {
                                s.eq_ignore_ascii_case("authorization")
                                    || s.eq_ignore_ascii_case("proxy-authorization")
                            })
                    });
            }
        }
    }
    let prefix = prefix
        .strip_suffix(['\'', '"'])
        .unwrap_or(prefix)
        .trim_end_matches([' ', '\t']);
    let Some(field) = prefix.strip_suffix(['=', ':']) else {
        return false;
    };
    let field = field.trim_end_matches([' ', '\t']);
    let field = field.strip_suffix(['\'', '"']).unwrap_or(field);
    field
        .rsplit(|c: char| !(c.is_ascii_alphanumeric() || "-_".contains(c)))
        .next()
        .is_some_and(credential_field)
}
