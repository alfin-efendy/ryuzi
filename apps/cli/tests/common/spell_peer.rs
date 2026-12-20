use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// The stand-in spell checker tools/spell-peer, built once per test binary.
pub fn peer() -> &'static Path {
    static BINARY: OnceLock<PathBuf> = OnceLock::new();
    BINARY.get_or_init(|| {
        let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/spell-peer");
        let target = package.join("target");
        let mut build = Command::new(env!("CARGO"));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            build.creation_flags(0x08000000);
        }
        assert!(build
            .args([
                "build",
                "--release",
                "--locked",
                "--quiet",
                "--manifest-path"
            ])
            .arg(package.join("Cargo.toml"))
            .arg("--target-dir")
            .arg(&target)
            .status()
            .unwrap()
            .success());
        target
            .join("release")
            .join(format!("spell-peer{}", std::env::consts::EXE_SUFFIX))
    })
}
