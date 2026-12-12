// A program, not the library: it opens the file it is given and sets its exit
// code, which `clippy.toml` bans for the library (requirement 19).
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use oxshogi::legacy::parser::parse_jkf_bytes;
use std::env;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let argv = env::args().collect::<Vec<_>>();
    if argv.len() != 2 {
        eprintln!("Usage: {} <JKF file>", argv[0]);
        std::process::exit(1);
    }
    let jkf = parse_jkf_bytes(&std::fs::read(&argv[1])?)?;
    // Not `ToUsi::to_usi_owned`: a record holding an illegal move is valid input
    // (R-RULE-002) and cannot be replayed, and that default method turns the
    // failure into a panic or an empty string.
    match jkf.try_to_usi_owned() {
        Ok(usi) => println!("{usi}"),
        Err(_) => {
            eprintln!("{}: the record cannot be replayed into a position", argv[1]);
            std::process::exit(1);
        }
    }
    Ok(())
}
