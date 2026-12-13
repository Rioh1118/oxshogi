//! # oxshogi
//!
//! 将棋の棋譜とルールを扱うライブラリ。同じ入力に
//! [tsshogi](https://github.com/sunfish-shogi/tsshogi) と同じ結果を返すことを目指す。
//! tsshogi とその作者の公式のものではなく、提携もしていない。
//!
//! 根のモジュールは tsshogi のモジュールと1対1に置く。置き場と `use` してよい向きは
//! `docs/architecture.md` にある。根のモジュールにあるのは、エラー（[`errors`]）、部品の手番・駒・向き・升・指し手・持ち駒・盤面と、
//! 局面（[`position`]）と、指し手の表記（[`text`]）と、時間の表示（[`helpers::time`]）と、分岐を持つ棋譜の木と見出し（[`record`]）。
//! 形式は、JKF の読み書き（[`jkf`]）と、KIF・KI2・BOD の読み書き（[`kakinoki`]）と、CSA の読み書き（[`csa`]）。書き手の改行は
//! [`ReturnCode`]。文字列から形式を見分けるのは [`detect`]。shogi-kifu-converter から取り込んだ読み書き（[`legacy`]）は、呼び出し側が無くなったら消す。

// 利用者は git のタグでこの crate を固定して使う。公開する項目がそのまま約束になる。
#![warn(missing_docs)]
// 利用者は Tauri のアプリで、panic はアプリを落とす。入力は他人が書いたファイルなので、
// 入力から届く経路に panic を置かない。
#![cfg_attr(not(test), deny(clippy::unimplemented, clippy::todo))]
#![cfg_attr(not(test), deny(clippy::unreachable, clippy::panic))]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]
#![cfg_attr(not(test), deny(clippy::indexing_slicing))]
// 上の lint はこの crate の中しか見ない。他の crate の panic するメソッドと、ファイル・
// ネットワーク・プロセスへの入口は `clippy.toml` が並べる（要件 19）。
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
// テストは `data/` の棋譜をファイルから読む。
#![cfg_attr(test, allow(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod board;
pub mod color;
pub mod csa;
pub mod detect;
pub mod direction;
pub mod errors;
pub mod hand;
pub mod helpers;
pub mod jkf;
pub mod kakinoki;
// 取り込んだ読み書きは、形式の段で根のモジュールへ移して消すので、添字を直さずに外す。
#[cfg_attr(not(test), allow(clippy::indexing_slicing))]
pub mod legacy;
pub mod moves;
pub mod piece;
pub mod position;
pub mod record;
pub mod square;
pub mod text;

pub use board::*;
pub use color::*;
pub use csa::*;
pub use detect::*;
pub use direction::*;
pub use errors::*;
pub use hand::*;
pub use helpers::time::*;
pub use helpers::ReturnCode;
pub use jkf::*;
pub use kakinoki::*;
pub use moves::*;
pub use piece::*;
pub use position::*;
pub use record::*;
pub use square::*;
pub use text::*;
