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
    // R-RULE-002: 反則手を含む棋譜も正しい入力で、局面を再生できないことがある。
    match jkf.try_to_usi_owned() {
        Ok(usi) => println!("{usi}"),
        Err(_) => {
            eprintln!("{}: the record cannot be replayed into a position", argv[1]);
            std::process::exit(1);
        }
    }
    Ok(())
}
