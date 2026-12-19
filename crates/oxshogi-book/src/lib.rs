//! # oxshogi-book
//!
//! やねうら王と ShogiGUI の定跡ファイルの読み書きと、Apery の定跡ファイルの読み。`oxshogi` に依る。局面の SFEN は `oxshogi` の読み手で読み、
//! 別に読み手を持たない。
//!
//! - テキスト定跡（`#YANEURAOU-DB2016`）: [`read_yaneuraou_db`] でメモリに展開し、[`write_yaneuraou_db`] で書く。局面の順に
//!   並んだファイルは、[`SortedYaneuraouDb`] で丸読みせずに引ける
//! - バイナリ定跡（`.ybb`）: [`YaneuraouYbb`] で丸読みせずに引き、[`write_yaneuraou_ybb`] で書く。開くときに読むのは頭の
//!   32 バイトだけ
//! - Apery の定跡（`.bin`）: [`AperyBin`] で丸読みせずに引く。開くときは何も読まない。書き手は無い
//! - ShogiGUI の定跡（`.sbk`）: [`read_shogigui_sbk`] でメモリに展開し、[`write_shogigui_sbk`] で書く。読み書きするのは、
//!   [`Book`] が持てる欄（局面と、指し手・回数）だけ
//! - 形式によらず引く: [`BookReader`]。候補手の先を定跡が続く限り辿るのは [`walk()`]
//! - 局面が無ければ先後を反転した局面でも引く（やねうら王の `FlippedBook`）: 読み手のラッパー [`FlippedBook`]
//! - 局面の鍵: [`BookKey`]。局面の SFEN から手数を落とした文字列で、同じ局面は書き方によらず同じ鍵になる
//!
//! ## 受け持つものと、呼び出し側に残すもの
//!
//! この crate はファイルを開かず、パスを扱わない。渡された読み手（`BufRead`・`Seek`）から読み、渡された書き手に書く。
//!
//! 呼び出し側に残すもの:
//!
//! - ファイルを開くこと、パスの扱い（Windows の `\\?\` の付かない形など）、拡張子から形式を決めること
//! - 読む前のファイルの大きさの上限。この crate が当てるのは、1行の長さと、展開した後の大きさの見積もり（[`DbLimits`]、`.sbk` は [`read_shogigui_sbk`] の引数）
//! - 失敗を利用者に見せる文と、次にすることの案内。エラーは理由と位置を値で返す
//! - 読みながらの記録（捨てた欄の数、最後の行の改行の有無、`.sbk` の局面を決められなかった局面の数）を記録に残すこと。値で返す

// 利用者は git のタグでこの crate を固定して使う。公開する項目がそのまま約束になる。
#![warn(missing_docs)]
// 利用者は Tauri のアプリで、panic はアプリを落とす。入力は配布された定跡ファイルなので、入力から届く経路に panic を置かない。
#![cfg_attr(not(test), deny(clippy::unimplemented, clippy::todo))]
#![cfg_attr(not(test), deny(clippy::unreachable, clippy::panic))]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]
#![cfg_attr(not(test), deny(clippy::indexing_slicing))]
// 上の lint はこの crate の中しか見ない。他の crate の panic するメソッドと、ファイル・
// ネットワーク・プロセスへの入口は `clippy.toml` が並べる（要件 19）。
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
