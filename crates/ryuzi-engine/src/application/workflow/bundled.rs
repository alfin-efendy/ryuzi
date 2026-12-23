//! The workflows Ryuzi ships (F12 R79, R80; ticket 55): `deep-research`, written here in Ryuzi's
//! own words (ADR 0046), with the description, phases, labels, log lines, schemas and limits of
//! the comparator's (chunk-5zsab5k8.js; fixtures/background/deep-research-print.json).

use super::lookup::{Definition, Source};
use super::validation;

const DEEP_RESEARCH: &str = include_str!("bundled/deep-research.js");

/// The bundled definitions, in the listing's order. A custom or plugin workflow of one's name
/// stands in its place ([`super::lookup::Catalog`]).
pub fn definitions() -> Vec<Definition> {
    vec![definition(DEEP_RESEARCH)]
}

fn definition(script: &str) -> Definition {
    // A checkout that ends its lines with CRLF reads as any workflow file does.
    let script = script.replace("\r\n", "\n");
    let meta = validation::read(&script).expect("a bundled workflow's meta");
    Definition {
        source: Source::BuiltIn,
        name: meta.name,
        description: meta.description,
        script,
        file: None,
    }
}
