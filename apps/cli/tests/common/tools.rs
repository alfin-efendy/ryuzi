//! Builds the programs under `tools/` that the tests run.

use std::env;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Builds the package `tools/<package>` into its own target directory, and returns a copy of its
/// program `program` that no later build replaces ([`build_in`]).
pub fn build(package: &str, program: &str) -> PathBuf {
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools");
    build_in(&tools.join(package), program)
}

/// Builds the package in the folder `package` while no other test process of this checkout builds
/// one, and returns a copy of its program named by its content. Cargo replaces the program it
/// built when the sources change, which Windows refuses while a test of another process runs it.
/// The copies of earlier sources stay in the package's target directory: a test process that
/// started before the change may still start one.
pub fn build_in(package: &Path, program: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    fs::create_dir_all(&folder).unwrap();
    let lock = fs::File::create(folder.join("test-tools.lock")).unwrap();
    // Released when the file closes, also when this process ends early.
    lock.lock().expect("lock the builds of the test programs");
    let target = package.join("target");
    let mut cargo = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cargo.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let status = cargo
        .env_remove("RYUZI_LIVE_OPENCODE_GO_KEY")
        .args(["build", "--release", "--locked", "--quiet"])
        .arg("--manifest-path")
        .arg(package.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(&target)
        .status()
        .unwrap_or_else(|error| panic!("run cargo to build {program}: {error}"));
    assert!(status.success(), "building {program} failed: {status}");
    let file = format!("{program}{}", env::consts::EXE_SUFFIX);
    let built = target.join("release").join(&file);
    let mut hasher = DefaultHasher::new();
    fs::read(&built).unwrap().hash(&mut hasher);
    let kept = target.join(format!("test-programs/{:016x}", hasher.finish()));
    let copy = kept.join(&file);
    if !copy.exists() {
        fs::create_dir_all(&kept).unwrap();
        // A copy that was cut off never has the program's name.
        let part = kept.join("part");
        fs::copy(&built, &part).unwrap();
        fs::rename(&part, &copy).unwrap();
    }
    copy
}
