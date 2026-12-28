//! やねうら王の `Move16`（`source/types.h`）と、USI の表記の変換。
//!
//! 下位から、移動先 7 ビット、移動元 7 ビット（打つ手では駒の番号）、打つ手 1 ビット、成り 1 ビット。番号は
//! [`crate::numbering`]。

use oxshogi::{parse_usi_move, MoveFrom};

use crate::numbering::{square_number, usi_square, DROP_PIECES};

const DROP: u16 = 1 << 14;
const PROMOTE: u16 = 1 << 15;

/// `Move16` を USI の表記にする。指し手でない値なら `None` を返す。
pub(super) fn usi_of_move16(raw: u16) -> Option<String> {
    let to = usi_square(raw & 0x7f)?;
    let from = (raw >> 7) & 0x7f;
    if raw & DROP != 0 {
        if raw & PROMOTE != 0 {
            return None;
        }
        let (_, _, letter) = DROP_PIECES.iter().find(|(number, _, _)| *number == from)?;
        return Some(format!("{letter}*{to}"));
    }
    // `none`、`resign`、`win`、null の手を表す値もここに当たる（`types.h` の MoveEnum）。
    if from == raw & 0x7f {
        return None;
    }
    let from = usi_square(from)?;
    let promote = if raw & PROMOTE != 0 { "+" } else { "" };
    Some(format!("{from}{to}{promote}"))
}

/// USI の指し手を `Move16` にする。同じ表記に読み戻せなければ `None` を返す。
///
/// 駒の小文字、玉を打つ手、成って打つ手、余分な文字の付いた指し手が当たる。
pub(super) fn move16_of_usi(usi_move: &str) -> Option<u16> {
    let (from, to, promote) = parse_usi_move(usi_move)?;
    let mut raw = square_number(to)?;
    match from {
        MoveFrom::Square(square) => raw |= square_number(square)? << 7,
        MoveFrom::Drop(kind) => {
            let (number, _, _) = DROP_PIECES.iter().find(|(_, piece, _)| *piece == kind)?;
            raw |= (number << 7) | DROP;
        }
    }
    if promote {
        raw |= PROMOTE;
    }
    (usi_of_move16(raw).as_deref() == Some(usi_move)).then_some(raw)
}
