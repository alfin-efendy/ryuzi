//! A controlled stand-in for aspell, hunspell and ispell in pipe mode (`-a`).
//!
//! The name it is started under picks its banner. It answers a few known words as misspelled,
//! every other word as correct, and appends its arguments and every line it reads or writes to
//! `<name>.log` beside the binary. See README.md.

use std::env;
use std::fs::OpenOptions;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

fn main() {
    let exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("spell-peer"));
    let name = exe
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(exe.with_file_name(format!("{name}.log")))
        .ok();
    let args: Vec<String> = env::args().skip(1).map(|arg| quoted(&arg)).collect();
    note(&mut log, "args", &format!("[{}]", args.join(",")));
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut say = |log: &mut Option<std::fs::File>, line: &str| {
        note(log, "out", &quoted(line));
        let _ = writeln!(out, "{line}");
        let _ = out.flush();
    };
    say(&mut log, banner(&name));
    let stdin = io::stdin();
    for line in stdin.lock().split(b'\n') {
        let Ok(line) = line else { break };
        let line = String::from_utf8_lossy(&line);
        let line = line.strip_suffix('\r').unwrap_or(&line);
        note(&mut log, "in", &quoted(line));
        if line.is_empty() || line == "!" || line == "%" {
            continue;
        }
        let words = line.strip_prefix('^').unwrap_or(line);
        let mut offset = 0;
        for word in words.split(' ') {
            if !word.is_empty() {
                say(&mut log, &answer(word, offset));
            }
            offset += word.len() + 1;
        }
        say(&mut log, "");
    }
}

fn banner(name: &str) -> &'static str {
    match name {
        "aspell" => "@(#) International Ispell Version 3.1.20 (but really Aspell 0.60.8)",
        "hunspell" => "@(#) International Ispell Version 3.2.06 (but really Hunspell 1.7.2)",
        _ => "@(#) International Ispell Version 3.4.05 11 Mar 2022",
    }
}

fn answer(word: &str, offset: usize) -> String {
    match word {
        "teh" => format!("& teh 3 {offset}: the, ten, tea"),
        "wrold" => format!("& wrold 2 {offset}: world, would"),
        "recieve" => format!("? recieve 0 {offset}: receive"),
        "qzxv" => format!("# qzxv {offset}"),
        "works" => "+ WORK".to_owned(),
        "spellchecker" => "-".to_owned(),
        _ => "*".to_owned(),
    }
}

fn note(log: &mut Option<std::fs::File>, kind: &str, value: &str) {
    if let Some(file) = log {
        let _ = writeln!(file, "{kind}\t{value}");
    }
}

/// `text` as a JSON string.
fn quoted(text: &str) -> String {
    let mut out = String::from('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
