#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use oxshogi::legacy::parser::parse_csa_bytes;
use std::env;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let argv = env::args().collect::<Vec<_>>();
    if argv.len() != 2 {
        eprintln!("Usage: {} <CSA file>", argv[0]);
        std::process::exit(1);
    }
    let jkf = parse_csa_bytes(&std::fs::read(&argv[1])?)?;
    println!("{}", serde_json::to_string_pretty(&jkf)?);
    Ok(())
}
