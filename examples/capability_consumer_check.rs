//! Validate a downstream capability declaration against this crate's contract.
//!
//! `cargo run --example capability_consumer_check -- path/to/declaration.json [--complete]`
//!
//! Exit code 1 means the declaration must not be accepted.

use lib_conxian_core::capability::ConsumerCapabilityDeclaration;

fn main() {
    let mut path = None;
    let mut complete = false;
    for arg in std::env::args().skip(1) {
        if arg == "--complete" {
            complete = true;
        } else {
            path = Some(arg);
        }
    }
    let Some(path) = path else {
        eprintln!("usage: capability_consumer_check <declaration.json> [--complete]");
        std::process::exit(2);
    };
    let source = std::fs::read_to_string(&path).expect("read declaration");
    let declaration: ConsumerCapabilityDeclaration = match serde_json::from_str(&source) {
        Ok(declaration) => declaration,
        Err(error) => {
            eprintln!("{path}: rejected at parse time: {error}");
            std::process::exit(1);
        }
    };
    let result = if complete {
        declaration.validate_complete()
    } else {
        declaration.validate()
    };
    match result {
        Ok(()) => println!(
            "{}: accepted against capability contract ({} chains)",
            declaration.consumer,
            declaration.chains.len()
        ),
        Err(error) => {
            eprintln!("{}: rejected: {error}", declaration.consumer);
            std::process::exit(1);
        }
    }
}
