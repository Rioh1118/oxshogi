//! # oxshogi-book
//!
//! やねうら王、Apery、ShogiGUI の定跡を読み、やねうら王と ShogiGUI の定跡を書く。
//!
//! - テキスト定跡（`#YANEURAOU-DB2016`）: [`read_yaneuraou_db`] でメモリに展開し、[`write_yaneuraou_db`] で書く。
//!   局面の順に並んだファイルは、全体を読み込まずに [`SortedYaneuraouDb`] で引ける
//! - バイナリ定跡（`.ybb`）: 全体を読み込まずに [`YaneuraouYbb`] で引き、[`write_yaneuraou_ybb`] で書く。
//!   開くときは先頭の 32 バイトだけを読む
//! - Apery の定跡（`.bin`）: 全体を読み込まずに [`AperyBin`] で引く。開くときは大きさだけを調べる。書き出しはできない
//! - ShogiGUI の定跡（`.sbk`）: [`read_shogigui_sbk`] でメモリに展開し、[`write_shogigui_sbk`] で書く。
//!   [`Book`] で表せる欄（局面、指し手、回数）だけを扱う
//! - 形式によらない引き方: [`BookReader`]。定跡が続く手数は [`walk()`] で調べる
//! - 先後を反転した局面でも引く: [`FlippedBook`]
//! - 定跡の鍵: [`BookKey`]。同じ局面は、書き方が違っても同じ鍵になる
//!
//! ## 呼び出し側が行うこと
//!
//! この crate はファイルを開かず、パスも扱わない。渡された `Read` から読み、渡された `Write` に書く。
//! 次のことは呼び出し側が行う。
//!
//! - ファイルを開く。パスを扱い（Windows の `\\?\` の付かない形など）、拡張子から形式を決める
//! - 読む前に、ファイルの大きさを制限する。この crate が制限するのは、1行の長さと、展開した後の大きさの見積もりだけ
//!   （[`DbLimits`]。`.sbk` は [`read_shogigui_sbk`] の引数）
//! - 失敗を利用者に説明する。エラーは、理由と位置を値で持つ
//! - 読めたが捨てた情報を記録する。捨てた欄の数、最後の行の改行の有無、`.sbk` で局面が決まらなかった項目の数を値で返す

// 公開した項目は、git のタグで固定して使う利用者への約束になる。
#![warn(missing_docs)]
// 利用者のアプリは panic で落ちる。配布された定跡を読むため、入力から届く経路に panic を置かない。
#![cfg_attr(not(test), deny(clippy::unimplemented, clippy::todo))]
#![cfg_attr(not(test), deny(clippy::unreachable, clippy::panic))]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]
#![cfg_attr(not(test), deny(clippy::indexing_slicing))]
// 上の lint は、ほかの crate の panic するメソッドを検出しない。ファイル、ネットワーク、プロセスへの入口と合わせて、
// `clippy.toml` に並べて止める（要件 19）。
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod apery_bin;
mod book;
mod error;
mod flipped;
mod key;
mod numbering;
mod reader;
mod shogigui_sbk;
mod walk;
mod yaneuraou_db;
mod yaneuraou_ybb;

pub use apery_bin::AperyBin;
pub use book::{Book, BookEntry, BookMove};
pub use error::{
    BookError, InvalidAperyBinError, InvalidBookKeyError, InvalidDbLineError, InvalidSbkError,
    InvalidYbbError, UnwritableError,
};
pub use flipped::{BookHit, FlippedBook};
pub use key::BookKey;
pub use reader::BookReader;
pub use shogigui_sbk::{read_shogigui_sbk, write_shogigui_sbk, ExpandedSbk};
pub use walk::{walk, BookLine, BookWalkStop, MAX_WALK_PLIES};
pub use yaneuraou_db::{
    read_yaneuraou_db, write_yaneuraou_db, DbLimits, ExpandedBook, SortedYaneuraouDb,
    DEFAULT_MAX_EXPANDED_BYTES, DEFAULT_MAX_LINE_BYTES,
};
pub use yaneuraou_ybb::{write_yaneuraou_ybb, YaneuraouYbb, YbbMoveDepth};
