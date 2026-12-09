//! Secret-like text in a line the user typed: the comparator shows a command's arguments with it
//! replaced, and keeps a command line that holds it out of the prompt history
//! (fixtures/discovery/slash-args-row-120x40.json, history-line-as-typed-120x40.json). The
//! families and their lengths are a static reading of the comparator's masking; the fixture
//! measured Anthropic keys, a Bearer value, a GitHub token, an AWS key id, a key after 'key=' and
//! a short 'sk-' word that stays as typed.

/// `text` with each secret-like span replaced by `<token>`, `Bearer <token>`, `Basic <token>` or
/// `<jwt>`.
pub fn masked(text: &str) -> String {
    text.to_owned()
}

/// Whether `text` holds secret-like text.
pub fn holds(_text: &str) -> bool {
    false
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
