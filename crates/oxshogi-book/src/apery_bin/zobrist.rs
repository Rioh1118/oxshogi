//! Apery の局面の鍵（Zobrist ハッシュ）。
//!
//! 乱数表は、`mt19937_64` を既定の種で動かし、駒の番号 0〜30 × マス目の番号 0〜80、持ち駒の種類 7 × 枚数 0〜18、後手番の印の
//! 順に1つずつ取ったもの（Apery の `Book::init` が取る順）。駒のない番号（0・15・16）の分も取る。省くと、後ろの値がずれる。

use oxshogi::{Color, Piece, PieceType, Position, Square};

use super::mt19937_64::{Mt19937_64, DEFAULT_SEED};
use crate::numbering::square_number;

/// 駒の番号の数。Apery の `Piece` の `Empty`（0）から、`PieceNone`（31）の手前まで。
const PIECE_NUMBERS: usize = 31;
const SQUARES: usize = 81;
const HAND_KINDS: usize = 7;
/// 持ち駒の枚数の種類。0〜18 枚。
const HAND_COUNTS: usize = 19;

/// 乱数表での持ち駒の順序。Apery の `HandPiece` と同じ。
const HAND_ORDER: [PieceType; HAND_KINDS] = [
    PieceType::Pawn,
    PieceType::Lance,
    PieceType::Knight,
    PieceType::Silver,
    PieceType::Gold,
    PieceType::Bishop,
    PieceType::Rook,
];

struct ZobristTable {
    pieces: [[u64; SQUARES]; PIECE_NUMBERS],
    hands: [[u64; HAND_COUNTS]; HAND_KINDS],
    white_to_move: u64,
}

// `const` にすると、使う箇所ごとに 21 KB の表が複製される。
static TABLE: ZobristTable = table();

// コンパイル時に計算するため、範囲外の添字はコンパイルエラーになる。
#[allow(clippy::indexing_slicing)]
const fn table() -> ZobristTable {
    let mut random = Mt19937_64::new(DEFAULT_SEED);
    let mut pieces = [[0u64; SQUARES]; PIECE_NUMBERS];
    let mut piece = 0;
    while piece < PIECE_NUMBERS {
        let mut square = 0;
        while square < SQUARES {
            pieces[piece][square] = random.next_u64();
            square += 1;
        }
        piece += 1;
    }
    let mut hands = [[0u64; HAND_COUNTS]; HAND_KINDS];
    let mut kind = 0;
    while kind < HAND_KINDS {
        let mut count = 0;
        while count < HAND_COUNTS {
            hands[kind][count] = random.next_u64();
            count += 1;
        }
        kind += 1;
    }
    ZobristTable {
        pieces,
        hands,
        white_to_move: random.next_u64(),
    }
}

/// 局面の鍵を返す。持ち駒が 19 枚以上ある局面は、Apery の定跡にないため `None` を返す。
pub(super) fn zobrist_key(position: &Position) -> Option<u64> {
    let mut key = 0;
    for square in Square::ALL {
        let Some(piece) = position.board().at(square) else {
            continue;
        };
        let square = usize::from(square_number(square)?);
        key ^= TABLE.pieces.get(piece_number(piece))?.get(square)?;
    }
    let hand = position.hand(position.color());
    for (row, kind) in TABLE.hands.iter().zip(HAND_ORDER) {
        let count = usize::try_from(hand.count(kind)).ok()?;
        key ^= row.get(count)?;
    }
    if position.color() == Color::White {
        key ^= TABLE.white_to_move;
    }
    Some(key)
}

/// Apery の `Piece` の番号。後手の駒は、先手の番号に 16 を足す。
fn piece_number(piece: Piece) -> usize {
    let black = match piece.kind() {
        PieceType::Pawn => 1,
        PieceType::Lance => 2,
        PieceType::Knight => 3,
        PieceType::Silver => 4,
        PieceType::Bishop => 5,
        PieceType::Rook => 6,
        PieceType::Gold => 7,
        PieceType::King => 8,
        PieceType::PromPawn => 9,
        PieceType::PromLance => 10,
        PieceType::PromKnight => 11,
        PieceType::PromSilver => 12,
        PieceType::Horse => 13,
        PieceType::Dragon => 14,
    };
    match piece.color() {
        Color::Black => black,
        Color::White => black + 16,
    }
}
