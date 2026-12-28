//! やねうら王のバイナリ定跡（`.ybb`）を読み書きする。
//!
//! 形式の出典はやねうら王の公開ソース（`yaneurao/YaneuraOu`、GPL-3.0）。読み手は obs-shogi の
//! `src-tauri/src/book/yaneuraou_ybb.rs`（版 `8645ca30`、MIT）を移したもの。obs-shogi の読み手は次のソースを読んで書いたもので、
//! コードは写していない。
//!
//! - 定跡の形: `source/book/book.cpp` の YbbMagic、read_ybb_header、read_ybb_index_entry、read_ybb_moves、
//!   find_ybb_bookmoves_on_the_fly（やねうら王の関数名。このリポジトリにはない）
//! - 局面の詰め方: `source/extra/sfen_packer.cpp` の `SfenPacker::pack`（なのは mini 由来のハフマン符号。cshogi と同じ並び）
//! - マス目・駒・指し手の番号: `source/types.h` の `Square` / `PieceType` / `Move16`
//!
//! 書き手は、上の形と、移した読み手と詰め方から書いた。やねうら王の書く側のソースは開いていない。
//!
//! ファイルの並び（数は全てリトルエンディアン）:
//!
//! ```text
//! 頭     32 バイト   "YANE-BINBOOK-V1\0"、局面の数 u64、フラグ u64（1 = 指し手に深さが付く）
//! 索引   44 バイト × 局面の数   詰めた局面 32 バイト、指し手の位置 u64（索引の終わりから）、手数 u16、指し手の数 u16
//!                                （詰めた局面のバイト列の昇順）
//! 指し手 4 か 6 バイト × 指し手の数   指し手 u16、評価値 i16、（フラグがあれば）深さ u16
//! ```
//!
//! 配布されている定跡には 1.5 GB のものがあるため、全体を読み込まない。引くたびに索引を二分探索し、1局面の指し手だけを読む
//! （エンジンの on-the-fly と同じ引き方）。

mod move16;
mod pack;
mod read;
mod write;

pub use read::YaneuraouYbb;
pub use write::{write_yaneuraou_ybb, YbbMoveDepth};

const MAGIC: &[u8; 16] = b"YANE-BINBOOK-V1\0";
const HEADER_BYTES: u64 = 32;
const INDEX_RECORD_BYTES: u64 = 44;
/// 指し手に深さが付くことを表すフラグ。
const FLAG_MOVE_DEPTH: u64 = 1;
const KNOWN_FLAGS: u64 = FLAG_MOVE_DEPTH;

/// 指し手1件のバイト数。
const fn move_record_bytes(has_depth: bool) -> u64 {
    if has_depth {
        6
    } else {
        4
    }
}

/// 先頭の `N` バイトを取り、`bytes` を残りに進める。足りなければ 0 で埋めた値を返す。
fn take<const N: usize>(bytes: &mut &[u8]) -> [u8; N] {
    match bytes.split_first_chunk::<N>() {
        Some((head, rest)) => {
            *bytes = rest;
            *head
        }
        None => [0; N],
    }
}

#[cfg(test)]
mod tests;
