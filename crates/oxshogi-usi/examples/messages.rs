//! エンジンへ送る命令を1行に書き、エンジンから届いた行を読む。プロセスと入出力は呼び出し側が持つ。
//!
//! `cargo run -p oxshogi-usi --example messages`

use oxshogi_usi::{EngineCommand, GoParams, GuiCommand, UsiPosition};
use std::time::Duration;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 局面と探索の条件を、エンジンの標準入力へ書く行にする。
    let position: UsiPosition = "startpos moves 7g7f 3c3d".parse()?;
    let go = GoParams {
        byoyomi: Some(Duration::from_secs(1)),
        ..GoParams::default()
    };
    for command in [GuiCommand::Position(position), GuiCommand::Go(go)] {
        println!("> {command}");
    }

    // エンジンの標準出力から届いた行を読む。
    for line in [
        "info depth 10 seldepth 14 score cp 52 nodes 123456 pv 2g2f 8c8d",
        "bestmove 2g2f ponder 8c8d",
    ] {
        let command: EngineCommand = line.parse()?;
        println!("< {command:?}");
    }
    Ok(())
}
