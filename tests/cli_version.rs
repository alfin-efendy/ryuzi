mod common;

#[test]
fn root_version_in_a_fresh_pipe() {
    let output = common::run_in_fresh_pipe(&["--version"]);

    assert_eq!(output.status.code(), Some(0));
    assert!(
        output.stderr.is_empty(),
        "unexpected stderr: {:?}",
        output.stderr
    );
    // The version field belongs to this package. The remaining bytes come from the measured contract.
    let expected = format!("{} (Ryuzi)\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(output.stdout, expected.as_bytes());
}
