//! Apery の定跡（`.bin`）の読み手。
//!
//! 形式は、Apery の公開ソース（`HiraokaTakuya/apery`、版 `d14471fc`、GPL-3.0）を読んで書いた。コードは写していない。
//! 読んだのは次の所（Apery の関数名。このリポジトリには無い）。
//!
//! - 項目の形と並び: `src/book.hpp` の `BookEntry`、`src/book.cpp` の `Book::binary_search`・`Book::probe`・`makeBook`
//! - 局面の鍵: `src/book.cpp` の `Book::init`・`Book::bookKey`、`src/mt64bit.hpp` の `MT64bit`
//! - 升・駒・持ち駒・指し手の番号: `src/square.hpp` の `Square`、`src/piece.hpp` の `Piece`・`HandPiece`、
//!   `src/move.hpp` の `Move`
//!
//! 鍵の乱数表は、ソースに値として書かれていない。`std::mt19937_64` を既定の種（5489）で回した出力を、決まった順に
//! 並べたもの。ここでは、その乱数の算法（C++ の規格の `mersenne_twister_engine` と、`mt19937_64` の定数）から同じ表を作る。
//!
//! ファイルの並び（数は全てリトルエンディアン。頭は無い）:
//!
//! ```text
//! 項目 16 バイト × 項目の数   局面の鍵 u64、指し手 u16、回数 u16、評価値 i32
//!                              （鍵の昇順。同じ鍵の項目は続けて並び、回数の多い順）
//! ```
//!
//! 局面の鍵は、盤の駒（駒 × 升）・手番の側の持ち駒（駒の種類 × 枚数）・後手番の印の乱数の排他的論理和。
//! 手番でない側の持ち駒は鍵に入らない。駒が1組そろった局面では、盤と手番の側の持ち駒から決まるため。
//!
//! 開くときは何も読まない（大きさだけを `seek` で求める）。引くたびに項目を二分探索して、1局面の項目だけを読む。

mod mt19937_64;
mod read;
mod zobrist;

pub use read::AperyBin;

/// 項目1件のバイト数。
const ENTRY_BYTES: u64 = 16;

#[cfg(test)]
mod tests;
