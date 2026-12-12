#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use oxshogi::legacy::converter::ToKif;
use oxshogi::legacy::parser::parse_jkf_bytes;
use std::env;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let argv = env::args().collect::<Vec<_>>();
    if argv.len() != 2 {
        eprintln!("Usage: {} <JKF file>", argv[0]);
        std::process::exit(1);
    }
    let jkf = parse_jkf_bytes(&std::fs::read(&argv[1])?)?;
    match jkf.try_to_kif_owned() {
        Ok(text) => print!("{text}"),
        Err(_) => {
            eprintln!("{}: the record cannot be spelled in KIF", argv[1]);
            std::process::exit(1);
        }
    }
    Ok(())
}
