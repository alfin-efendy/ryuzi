//! `docs-check`: the command behind `make docs-check` and `make docs-index`.

mod adr;
mod check;
mod files;
mod index;
mod oldids;
mod parse;
mod paths;
mod repo;

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: docs-check check|index [--root DIR]";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(cmd) = args.next() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let mut root = PathBuf::from(".");
    while let Some(a) = args.next() {
        match (a.as_str(), args.next()) {
            ("--root", Some(dir)) => root = PathBuf::from(dir),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    match cmd.as_str() {
        "check" => {
            let failures = check::run(&root);
            for f in &failures {
                println!("{f}");
            }
            if failures.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        "index" => {
            let Some(folder) = repo::root_folder(&root) else {
                eprintln!(
                    "docs-check: no docs/specs/<date>-product-parity folder under {}",
                    root.display()
                );
                return ExitCode::from(2);
            };
            let path = folder.dir.join("index.md");
            match std::fs::write(&path, index::render(&root)) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("docs-check: cannot write {}: {e}", path.display());
                    ExitCode::from(2)
                }
            }
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
