//! 将棋の GUI とエンジンがやりとりする USI のメッセージを読み書きし、エンジン1本とのやりとりの手順を管理するライブラリ。
//!
//! # メッセージを読み書きする
//!
//! GUI からの命令は [`GuiCommand`]、エンジンからの返事は [`EngineCommand`] で表す。
//! 読むには [`str::parse`]、書くには [`ToString::to_string`] を使う。
//!
//! - 読むときは、行末の `\r` と `\n` を無視する。行の途中に改行があれば、エラーにする
//! - UTF-8 として読めず、置き換え文字（U+FFFD）になった文字があっても、panic しない
//! - 書いた文字列は、行末の改行を含まない
//! - `setoption` の値は、行末までをそのまま扱う。空白を含むパスも、値を変えずに読み書きできる
//!
//! # エンジンとやりとりする
//!
//! [`UsiMachine`] に、エンジンの出力した行と、準備や探索のリクエストを渡す。
//! エンジンに書く命令と、リクエストの答えは、[`Effect`] として順に返る。
//!
//! # 呼び出し側が行うこと
//!
//! このライブラリは、プロセス、標準入出力、時計を使わない。次のことは、呼び出し側が行う。
//!
//! - エンジンのプロセスを起動し、終了させる。Windows でコンソールのウィンドウを出さない設定（`CREATE_NO_WINDOW`）と、
//!   macOS の隔離の属性と起動の確認への対応を含む
//! - 標準出力を行に分け、長すぎる行を切る
//! - 出力のバイト列を文字列にする。UTF-8 として読めないバイトと、Shift_JIS で出力するエンジンへの対応を含む
//! - 命令に改行を付けて書く。`\r\n` が必要なエンジンでは、`\r\n` を付ける
//! - UTF-8 でないパスを必要とするエンジンのために、`setoption` の値をバイト列に直す
//! - `usiok`、`readyok`、`bestmove` を待つ時間と、書き込みを待つ時間の上限を決める

#![warn(missing_docs)]
// エンジンの出力を読むため、入力によって panic するとアプリ全体が落ちる。
#![cfg_attr(not(test), deny(clippy::unimplemented, clippy::todo))]
#![cfg_attr(not(test), deny(clippy::unreachable, clippy::panic))]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]
#![cfg_attr(not(test), deny(clippy::indexing_slicing))]
// panic する外部のメソッドと、ファイル、ネットワーク、プロセスを使う関数を `clippy.toml` で禁止する（要件 19）。
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
// テストは `data/` にあるエンジンの出力を読む。
#![cfg_attr(test, allow(clippy::disallowed_methods, clippy::disallowed_types))]

mod engine;
mod error;
mod gui;
mod machine;
mod option;
mod words;

#[cfg(test)]
#[path = "../../oxshogi/tests/support/config.rs"]
mod test_config;

pub use engine::{
    BestMove, Checkmate, EngineCommand, Id, InfoField, Score, ScoreBound, ScoreValue,
};
pub use error::{InvalidOptionLineError, InvalidUsiMessageError};
pub use gui::{GameResult, GoParams, GuiCommand, MateLimit, SetOption, UsiPosition};
pub use machine::{
    Asked, Effect, EngineEnd, EngineInfo, MateAnswer, SearchId, SearchLine, StopReply, Ticket,
    UsiMachine, UsiMachineError, MAX_COMBO_VARS, MAX_DECLARED_BYTES, MAX_INFO_STRING_BYTES,
    MAX_OPTIONS, MAX_OPTION_VALUE,
};
pub use option::{OptionDefinition, OptionKind};
