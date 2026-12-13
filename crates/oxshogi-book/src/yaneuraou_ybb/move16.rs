//! やねうら王の `Move16`（`source/types.h`）と、USI の指し手の文字列を行き来する。
//!
//! 下位 7 ビットが行き先、次の 7 ビットが元の升（打つ手は駒の種類）、1<<14 が打つ手、1<<15 が成り。升の番号は
//! 1一 = 0、1二 = 1 … 9九 = 80（筋 - 1）× 9 +（段 - 1）。

use oxshogi::{parse_usi_move, MoveFrom, PieceType, Square};

const DROP: u16 = 1 << 14;
const PROMOTE: u16 = 1 << 15;

/// 打つ駒の番号（`types.h` の PieceType: 歩1 香2 桂3 銀4 角5 飛6 金7）と USI の文字。
const DROP_PIECES: [(u16, PieceType, char); 7] = [
    (1, PieceType::Pawn, 'P'),
    (2, PieceType::Lance, 'L'),
    (3, PieceType::Knight, 'N'),
    (4, PieceType::Silver, 'S'),
    (5, PieceType::Bishop, 'B'),
    (6, PieceType::Rook, 'R'),
    (7, PieceType::Gold, 'G'),
];

/// やねうら王の升の番号を USI の文字列にする。
fn usi_square(sq: u16) -> Option<String> {
    (sq < 81).then(|| {
        let file = sq / 9 + 1;
        let rank = (sq % 9) as u8;
        format!("{file}{}", char::from(b'a' + rank))
    })
}

fn square_number(square: Square) -> Option<u16> {
    let (file, rank) = (square.file(), square.rank());
    if !(1..=9).contains(&file) || !(1..=9).contains(&rank) {
        return None;
    }
    u16::try_from((file - 1) * 9 + (rank - 1)).ok()
}

/// `Move16` を USI の指し手の文字列にする。指し手でない値（打つ手と成りが両方立つ、元と行き先が同じ、盤の外）は `None`。
pub(super) fn usi_of_move16(raw: u16) -> Option<String> {
    let to = usi_square(raw & 0x7f)?;
    let from = (raw >> 7) & 0x7f;
    if raw & DROP != 0 {
        // 打つ手は成らない。
        if raw & PROMOTE != 0 {
            return None;
        }
        let (_, _, letter) = DROP_PIECES.iter().find(|(number, _, _)| *number == from)?;
        return Some(format!("{letter}*{to}"));
    }
    // 元の升と行き先が同じ値は指し手ではない（`none` / `resign` / `win` / null の手を表す値。`types.h` の MoveEnum）
    if from == raw & 0x7f {
        return None;
    }
    let from = usi_square(from)?;
    let promote = if raw & PROMOTE != 0 { "+" } else { "" };
    Some(format!("{from}{to}{promote}"))
}

/// USI の指し手の文字列を `Move16` にする。書いた値を読み戻して同じ文字列にならないもの（小文字の打つ駒、玉を打つ手、
/// 成って打つ手、後ろの余計な字）は `None`。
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
