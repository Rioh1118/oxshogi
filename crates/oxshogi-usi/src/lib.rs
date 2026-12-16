//! # oxshogi-usi
//!
//! USI のエンジンとのメッセージ（GUI からの命令 [`GuiCommand`] と、エンジンからの返事 [`EngineCommand`]）の読み書き。
//! `oxshogi` に依る。指し手と局面の文字列は `oxshogi` の読み手で読み、別に読み手を持たない。
//!
//! 読むのは [`std::str::FromStr`]（`line.parse::<EngineCommand>()`）、書くのは [`std::fmt::Display`]（`command.to_string()`）。
//!
//! エンジン1本とのやりとりの手順（名前の問い合わせ、準備、探索、止める、閉じる）は、状態機械 [`machine::UsiMachine`] が持つ。
//! 受けた行と手順のリクエストを渡すと、書く命令と答えを [`machine::Effect`] として出た順に返す。
//!
//! ## 受け持つものと、呼び出し側に残すもの
//!
//! この crate は文字列を受けて文字列を返す。プロセス・標準入出力・時計・非同期の実行環境に触らず、OS で分けた
//! コード（`cfg(windows)` など）も持たない。OS の違いのうち、文字列の層に届くものだけを受け持つ。
//!
//! - **行末**: 読む関数は、行末の `\r` と `\n` を落としてから読む。Windows のエンジンが返す `\r\n` の行を、呼び出し側が
//!   `\n` だけで切っても同じに読む。行の途中の改行は、2行を1つに渡したものとして断る（[`InvalidUsiMessageError::LineBreak`]）
//! - **書く行**: 書いた行は行末の改行を持たない。呼び出し側が `\n` を足して書く。文字列を持つ命令（[`SetOption`]、
//!   [`UsiPosition`]）は、作るときに `\r`・`\n`・NUL を断るので、書いた行がエンジンの側で2行に割れない
//! - **値**: `setoption` の値は行末までの1つの値で、空白を詰めない（Windows のパス、日本語、空白、`\`）
//! - **文字コード**: 文字列（UTF-8）を受ける。置き換え文字を含む行でも panic しない
//!
//! 呼び出し側に残すもの:
//!
//! - エンジンのプロセスを起こすこと、落とすこと。Windows でコンソールのウィンドウを出さないこと（`CREATE_NO_WINDOW`）、
//!   macOS の隔離の属性と起動の確認
//! - 標準出力から行を切り出すこと、長すぎる行を切ること
//! - 書く行に改行を足すこと。`\r\n` を求めるエンジンがあれば、それに合わせること
//! - エンジンの出力のバイト列を文字列にすること（UTF-8 として読めないバイトの扱い、Shift_JIS で返すエンジン）
//! - `setoption` の値のパスを、UTF-8 でないバイト列で求めるエンジンへ渡すこと
//! - 待つ上限の時間（`usiok`・`readyok`・`bestmove` を待つ時間、書き込みが詰まったと見なす時間）。状態機械は時計を持たない

// 利用者は git のタグでこの crate を固定して使う。公開する項目がそのまま約束になる。
#![warn(missing_docs)]
// 利用者は Tauri のアプリで、panic はアプリを落とす。入力はエンジンが返した行なので、入力から届く経路に panic を置かない。
#![cfg_attr(not(test), deny(clippy::unimplemented, clippy::todo))]
#![cfg_attr(not(test), deny(clippy::unreachable, clippy::panic))]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]
#![cfg_attr(not(test), deny(clippy::indexing_slicing))]
// 上の lint はこの crate の中しか見ない。他の crate の panic するメソッドと、ファイル・
// ネットワーク・プロセスへの入口は `clippy.toml` が並べる（要件 19）。
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
// テストはエンジンの応答の見本を `data/` から読む。
#![cfg_attr(test, allow(clippy::disallowed_methods, clippy::disallowed_types))]

mod engine;
mod error;
mod gui;
mod machine;
mod option;
mod words;

// 性質のテストの種と件数（`oxshogi` の `tests/support/config.rs`）。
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
