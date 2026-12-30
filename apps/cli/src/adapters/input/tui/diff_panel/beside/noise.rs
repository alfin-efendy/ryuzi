//! Which files are a test or were written by a tool: the list beside the transcript folds them.

/// The folders whose files are tests, and the ends of a test's name before its extension.
const TEST_FOLDERS: [&str; 10] = [
    "test",
    "tests",
    "spec",
    "specs",
    "__tests__",
    "__mocks__",
    "__snapshots__",
    "__fixtures__",
    "fixtures",
    "testdata",
];
const TEST_ENDS: [&str; 4] = [".test", ".spec", "_test", "_spec"];

/// The folders whose files a tool wrote or that hold others' code.
const TOOL_FOLDERS: [&str; 18] = [
    "dist",
    "build",
    "out",
    "output",
    "node_modules",
    "vendor",
    "vendored",
    "third_party",
    "third-party",
    "external",
    ".next",
    ".nuxt",
    ".svelte-kit",
    "coverage",
    "__pycache__",
    ".tox",
    "venv",
    ".venv",
];
const TOOL_ENDS: [&str; 11] = [
    ".min",
    "-min",
    ".bundle",
    ".generated",
    ".gen",
    ".auto",
    "_generated",
    "_gen",
    ".grpc",
    ".swagger",
    ".openapi",
];
const LOCKS: [&str; 5] = [
    "package-lock.json",
    "pnpm-lock.yaml",
    "bun.lockb",
    "shrinkwrap.json",
    "npm-shrinkwrap.json",
];
/// The whole ends of other names a tool writes.
const WRITTEN: [&str; 11] = [
    ".lock", ".snap", ".d.ts", ".pb.go", ".pb.js", ".pb.ts", ".pb.py", ".pb.rb", ".pb.h", "_pb.py",
    "_pb2.py",
];

/// Whether the file at `path`, whose parts `/` separates, is a test or written by a tool.
pub fn is_noise(path: &str) -> bool {
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
    let folders: Vec<&str> = folders.split('/').collect();
    let named = |names: &[&str]| folders.iter().any(|folder| names.contains(folder));
    let compiled = folders
        .windows(2)
        .any(|pair| pair[0] == "target" && ["release", "debug"].contains(&pair[1]));
    let generated = folders.iter().any(|folder| folder.ends_with(".generated"));
    if named(&TEST_FOLDERS) || named(&TOOL_FOLDERS) || compiled || generated {
        return true;
    }
    let name = name.to_lowercase();
    // `a.test.ts`: the name without an extension of letters.
    let stem = name.rsplit_once('.').and_then(|(stem, extension)| {
        let letters = !extension.is_empty() && extension.bytes().all(|b| b.is_ascii_lowercase());
        letters.then_some(stem)
    });
    let ends = |ends: &[&str]| {
        ends.iter()
            .any(|end| stem.is_some_and(|stem| stem.ends_with(end)))
    };
    ends(&TEST_ENDS)
        || ends(&TOOL_ENDS)
        || LOCKS.contains(&name.as_str())
        || WRITTEN.iter().any(|end| name.ends_with(end))
}

#[cfg(test)]
mod tests {
    use super::is_noise;

    #[test]
    fn tests_and_what_a_tool_wrote_are_told_from_other_files() {
        for path in [
            "tests/one.rs",
            "a/__snapshots__/b.txt",
            "src/a.test.ts",
            "src/a_test.go",
            "Cargo.lock",
            "web/package-lock.json",
            "x/node_modules/y/index.js",
            "target/release/x",
            "src/api.generated/x.ts",
            "a.min.js",
            "types.d.ts",
            "b_pb2.py",
            "A.GENERATED.CS",
        ] {
            assert!(is_noise(path), "{path}");
        }
        for path in [
            "a.txt",
            "src/lib.rs",
            "test.rs",
            "contests/a.rs",
            "target/doc/a",
            "attest.ts",
            "src/testing/a.rs",
        ] {
            assert!(!is_noise(path), "{path}");
        }
    }
}
