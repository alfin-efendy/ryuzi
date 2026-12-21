//! How an environment variable's value reads as yes or no: the debug switches, the screen-reader
//! settings, `RYUZI_ALTGR_AS_TEXT` and `RYUZI_HIDE_CWD` read it alike, each with its own trim.

/// Yes for `1`, `true`, `yes` or `on`, no for `0`, `false`, `no` or `off`, in any case, around
/// whitespace; none for any other value.
pub(crate) fn yes_or_no(value: &str) -> Option<bool> {
    spelled(value.trim())
}

/// [`yes_or_no`] of a value its reader trimmed itself.
pub(crate) fn spelled(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// Values and what [`yes_or_no`] reads them as: case, whitespace, each spelling, empty, missing
/// and unknown values. Rust's trim removes U+0085 and keeps U+FEFF.
#[cfg(test)]
pub(crate) const CASES: &[(Option<&str>, Option<bool>)] = &[
    (None, None),
    (Some(""), None),
    (Some("  "), None),
    (Some("1"), Some(true)),
    (Some("true"), Some(true)),
    (Some("yes"), Some(true)),
    (Some("on"), Some(true)),
    (Some("TRUE"), Some(true)),
    (Some("Yes"), Some(true)),
    (Some("oN"), Some(true)),
    (Some(" on "), Some(true)),
    (Some("\ttrue\r\n"), Some(true)),
    (Some("\u{85}1"), Some(true)),
    (Some("0"), Some(false)),
    (Some("false"), Some(false)),
    (Some("no"), Some(false)),
    (Some("off"), Some(false)),
    (Some("FALSE"), Some(false)),
    (Some(" No "), Some(false)),
    (Some("Off\n"), Some(false)),
    (Some("1\u{feff}"), None),
    (Some("2"), None),
    (Some("y"), None),
    (Some("maybe"), None),
    (Some("t rue"), None),
];

#[test]
fn values_read_as_yes_no_or_neither() {
    for &(value, expected) in CASES {
        assert_eq!(value.and_then(yes_or_no), expected, "{value:?}");
    }
}
