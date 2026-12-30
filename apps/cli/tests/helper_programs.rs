//! How the tests build the programs under `tools/` that they run, when several test processes
//! do so at the same time (`common/tools.rs`).

mod common;

use std::env;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};

use common::tools::build_in;
use common::FreshDirs;

/// Names the package that a process started by the test below builds and runs.
const PACKAGE: &str = "HELPER_PROGRAM_PACKAGE";

/// Writes the program's source: it prints `text`, then runs until its input closes.
fn write_source(package: &Path, text: &str) {
    let source = format!(
        "fn main() {{ println!({text:?}); let _ = std::io::stdin().read_line(&mut String::new()); }}\n"
    );
    fs::write(package.join("src/main.rs"), source).unwrap();
}

/// Builds the program and starts it, and returns it with the line it printed.
fn first_use(package: &Path) -> (Child, String) {
    let mut child = Command::new(build_in(package, "helper"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    (child, line.trim_end().to_owned())
}

#[test]
fn processes_that_start_together_after_a_change_all_run_the_new_program() {
    if let Some(package) = env::var_os(PACKAGE) {
        let (mut child, line) = first_use(Path::new(&package));
        assert_eq!(line, "new");
        // The program runs on while the other processes build.
        std::thread::sleep(std::time::Duration::from_millis(500));
        drop(child.stdin.take());
        assert!(child.wait().unwrap().success());
        return;
    }
    let dirs = FreshDirs::new();
    let package = dirs.harness().join("helper");
    fs::create_dir_all(package.join("src")).unwrap();
    fs::write(
        package.join("Cargo.toml"),
        "[package]\nname = \"helper\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    fs::write(
        package.join("Cargo.lock"),
        "version = 4\n\n[[package]]\nname = \"helper\"\nversion = \"0.0.0\"\n",
    )
    .unwrap();
    write_source(&package, "old");
    let (mut earlier, line) = first_use(&package);
    assert_eq!(line, "old");
    write_source(&package, "new");
    let processes: Vec<Child> = (0..12)
        .map(|_| {
            Command::new(env::current_exe().unwrap())
                .args([
                    "--exact",
                    "processes_that_start_together_after_a_change_all_run_the_new_program",
                ])
                .env(PACKAGE, &package)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let failures: Vec<String> = processes
        .into_iter()
        .map(|process| process.wait_with_output().unwrap())
        .filter(|output| !output.status.success())
        .map(|output| {
            let text = [output.stdout, output.stderr].concat();
            String::from_utf8_lossy(&text).into_owned()
        })
        .collect();
    assert!(
        earlier.try_wait().unwrap().is_none(),
        "the earlier program ended"
    );
    drop(earlier.stdin.take());
    earlier.wait().unwrap();
    assert!(
        failures.is_empty(),
        "{} of 12 failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
