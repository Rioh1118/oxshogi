//! `.sbk` の指し手の 32 ビットと、USI の指し手の文字列を行き来する。ビットの並びは [`super`] の冒頭。

use oxshogi::{Color, MoveFrom, PieceType, Position, Square};

const PROMOTE: u32 = 1 << 19;
const WHITE_PIECE: u32 = 0x10;
const WHITE_MOVE: u32 = 1 << 31;

/// 駒の番号（後手の印を除く）。13 は使わない（金は成らない）。
const PIECE_NUMBERS: [(u32, PieceType); 14] = [
    (1, PieceType::Pawn),
    (2, PieceType::Lance),
    (3, PieceType::Knight),
    (4, PieceType::Silver),
    (5, PieceType::Gold),
    (6, PieceType::Bishop),
    (7, PieceType::Rook),
    (8, PieceType::King),
    (9, PieceType::PromPawn),
    (10, PieceType::PromLance),
    (11, PieceType::PromKnight),
    (12, PieceType::PromSilver),
    (14, PieceType::Horse),
    (15, PieceType::Dragon),
];

/// 打てる駒の番号と USI の文字。
const DROP_LETTERS: [(u32, char); 7] = [
    (1, 'P'),
    (2, 'L'),
    (3, 'N'),
    (4, 'S'),
    (5, 'G'),
    (6, 'B'),
    (7, 'R'),
];

fn piece_number(kind: PieceType) -> Option<u32> {
    PIECE_NUMBERS
        .iter()
        .find(|(_, piece)| *piece == kind)
        .map(|(number, _)| *number)
}

/// 筋と段（どちらも 1〜9）を USI の升にする。
fn usi_square(file: u32, rank: u32) -> Option<String> {
    let in_board = |n: u32| (1..=9).contains(&n);
    (in_board(file) && in_board(rank))
        .then(|| format!("{file}{}", char::from(b'a' + rank as u8 - 1)))
}

/// 指し手の 32 ビットを USI の指し手の文字列にする。指し手でない値（盤の外の升、元と行き先が同じ、打てない駒を打つ、
/// 成って打つ）は `None`。
pub(super) fn usi_of_sbk_move(raw: u32) -> Option<String> {
    let nibble = |shift: u32| (raw >> shift) & 0xf;
    let (from_rank, from_file, to_rank, to_file) = (nibble(0), nibble(4), nibble(8), nibble(12));
    let to = usi_square(to_file, to_rank)?;
    let promote = raw & PROMOTE != 0;
    if from_rank == 0 && from_file == 0 {
        if promote {
            return None;
        }
        let piece = (raw >> 24) & 0xf;
        let (_, letter) = DROP_LETTERS.iter().find(|(number, _)| *number == piece)?;
        return Some(format!("{letter}*{to}"));
    }
    if (from_file, from_rank) == (to_file, to_rank) {
        return None;
    }
    let from = usi_square(from_file, from_rank)?;
    Some(format!("{from}{to}{}", if promote { "+" } else { "" }))
}

/// 局面 `position` で指す USI の指し手 `usi_move` を、指し手の 32 ビットにする。動かす駒と取る駒は局面から求める。
/// 局面で作れない手（元に駒が無い）か、書いた値を読み戻して同じ文字列にならない手は `None`。
pub(super) fn sbk_move_of(position: &Position, usi_move: &str) -> Option<u32> {
    let played = position.create_move_by_usi(usi_move)?;
    let square_bits = |square: Square| -> Option<u32> {
        let file = u32::try_from(square.file()).ok()?;
        let rank = u32::try_from(square.rank()).ok()?;
        Some((file << 4) | rank)
    };
    let mut raw = square_bits(played.to())? << 8;
    if let MoveFrom::Square(from) = played.from() {
        raw |= square_bits(from)?;
    }
    if played.promote() {
        raw |= PROMOTE;
    }
    if let Some(captured) = played.captured_piece_type() {
        raw |= piece_number(captured)? << 20;
    }
    raw |= piece_number(played.piece_type())? << 24;
    if played.color() == Color::White {
        raw |= (WHITE_PIECE << 24) | WHITE_MOVE;
    }
    (usi_of_sbk_move(raw).as_deref() == Some(usi_move)).then_some(raw)
}
