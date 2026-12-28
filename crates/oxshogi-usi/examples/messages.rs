//! エンジンに書く命令を作り、エンジンの出力した行を読む。
//!
//! `cargo run -p oxshogi-usi --example messages`

use oxshogi_usi::{EngineCommand, GoParams, GuiCommand, UsiPosition};
use std::time::Duration;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let position: UsiPosition = "startpos moves 7g7f 3c3d".parse()?;
    let go = GoParams {
        byoyomi: Some(Duration::from_secs(1)),
        ..GoParams::default()
    };
    for command in [GuiCommand::Position(position), GuiCommand::Go(go)] {
        println!("> {command}");
    }

    for line in [
        "info depth 10 seldepth 14 score cp 52 nodes 123456 pv 2g2f 8c8d",
        "bestmove 2g2f ponder 8c8d",
    ] {
        let command: EngineCommand = line.parse()?;
        println!("< {command:?}");
    }
    Ok(())
}
