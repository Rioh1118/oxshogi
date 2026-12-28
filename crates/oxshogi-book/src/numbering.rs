//! やねうら王と Apery の定跡で使う、マス目の番号と打つ駒の番号。2つのエンジンで値は同じ。
//!
//! - マス目の番号: 1一 = 0、1二 = 1 … 9九 = 80（（筋 - 1）× 9 +（段 - 1））。やねうら王の `source/types.h` の `Square`、
//!   Apery の `src/square.hpp` の `Square`
//! - 打つ駒の番号: 歩1 香2 桂3 銀4 角5 飛6 金7。やねうら王の `source/types.h` の `PieceType`、Apery の
//!   `src/piece.hpp` の `PieceType`

use oxshogi::{PieceType, Square};

/// 打つ駒の番号と、USI の文字。
pub(crate) const DROP_PIECES: [(u16, PieceType, char); 7] = [
    (1, PieceType::Pawn, 'P'),
    (2, PieceType::Lance, 'L'),
    (3, PieceType::Knight, 'N'),
    (4, PieceType::Silver, 'S'),
    (5, PieceType::Bishop, 'B'),
    (6, PieceType::Rook, 'R'),
    (7, PieceType::Gold, 'G'),
];

/// 番号のマス目を USI の表記で返す。盤の外の番号なら `None` を返す。
pub(crate) fn usi_square(number: u16) -> Option<String> {
    (number < 81).then(|| {
        let file = number / 9 + 1;
        let rank = (number % 9) as u8;
        format!("{file}{}", char::from(b'a' + rank))
    })
}

/// マス目の番号を返す。盤の外なら `None` を返す。
pub(crate) fn square_number(square: Square) -> Option<u16> {
    let (file, rank) = (square.file(), square.rank());
    if !(1..=9).contains(&file) || !(1..=9).contains(&rank) {
        return None;
    }
    u16::try_from((file - 1) * 9 + (rank - 1)).ok()
}
