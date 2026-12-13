//! 局面を、やねうら王の詰めた局面（32 バイト、`source/extra/sfen_packer.cpp` の `SfenPacker::pack` の形）にする。
//!
//! 下位のビットから、手番 1 ビット、先手と後手の玉の升 7 ビットずつ、玉を除く盤の 81 升を升の番号の順に、両者の持ち駒、
//! 駒箱（盤にも持ち駒にも無い駒）の順に、駒ごとのハフマン符号で詰める。

use oxshogi::{unpromoted_piece_type, Color, PieceType, Position, Square};

/// 駒の種類の番号（`PieceType`）。歩1 香2 桂3 銀4 角5 飛6 金7。
fn kind_number(kind: PieceType) -> Option<usize> {
    Some(match kind {
        PieceType::Pawn => 1,
        PieceType::Lance => 2,
        PieceType::Knight => 3,
        PieceType::Silver => 4,
        PieceType::Bishop => 5,
        PieceType::Rook => 6,
        PieceType::Gold => 7,
        _ => return None,
    })
}

/// 盤上の符号（成りと先後の前）と、そのビット数。添字は `kind_number`。0 は空の升。
const BOARD_CODE: [(u32, usize); 8] = [
    (0x00, 1),
    (0x01, 2),
    (0x03, 4),
    (0x0b, 4),
    (0x07, 4),
    (0x1f, 6),
    (0x3f, 6),
    (0x0f, 5),
];
/// 駒箱の符号。
const BOX_CODE: [(u32, usize); 8] = [
    (0x00, 1),
    (0x02, 2),
    (0x09, 4),
    (0x0d, 4),
    (0x0b, 4),
    (0x2f, 6),
    (0x3f, 6),
    (0x1b, 5),
];
/// 駒の種類ごとの1組の枚数。
const FULL_SET: [u32; 8] = [0, 18, 4, 4, 4, 2, 2, 4];
/// 持ち駒と駒箱を書く順（歩 香 桂 銀 金 角 飛）。
const HAND_ORDER: [(usize, PieceType); 7] = [
    (1, PieceType::Pawn),
    (2, PieceType::Lance),
    (3, PieceType::Knight),
    (4, PieceType::Silver),
    (7, PieceType::Gold),
    (5, PieceType::Bishop),
    (6, PieceType::Rook),
];
const GOLD: usize = 7;
/// 玉が盤に無いときの升の番号（`SQ_NB`）。
const NO_KING: u32 = 81;

/// 下位のビットから詰めていく 256 ビットの入れ物。
struct Bits {
    data: [u8; 32],
    cursor: usize,
}

impl Bits {
    fn push(&mut self, value: u32, n: usize) -> Option<()> {
        for i in 0..n {
            let byte = self.data.get_mut(self.cursor / 8)?;
            if value & (1 << i) != 0 {
                *byte |= 1 << (self.cursor % 8);
            }
            self.cursor += 1;
        }
        Some(())
    }

    fn push_code(&mut self, (code, n): (u32, usize)) -> Option<()> {
        self.push(code, n)
    }
}

/// やねうら王の升の番号の順（1一、1二 … 9九）の升。
fn square_of(number: usize) -> Square {
    Square::new((number / 9 + 1) as i32, (number % 9 + 1) as i32)
}

/// 局面を詰める。駒が1組を超えるか、同じ側に玉が2枚以上ある局面は `None`（定跡の鍵にできる局面は詰められる）。
pub(super) fn pack(position: &Position) -> Option<[u8; 32]> {
    let board = position.board();
    let mut kings = [NO_KING; 2];
    for (number, king) in (0u32..81).zip((0..81).map(square_of)) {
        if let Some(piece) = board
            .at(king)
            .filter(|piece| piece.kind() == PieceType::King)
        {
            let slot = kings.get_mut(color_bit(piece.color()) as usize)?;
            if *slot != NO_KING {
                return None;
            }
            *slot = number;
        }
    }

    let mut bits = Bits {
        data: [0; 32],
        cursor: 0,
    };
    bits.push(color_bit(position.color()), 1)?;
    let [black_king, white_king] = kings;
    bits.push(black_king, 7)?;
    bits.push(white_king, 7)?;

    let mut left = FULL_SET;
    for square in (0..81).map(square_of) {
        let Some(piece) = board.at(square) else {
            bits.push_code(*BOARD_CODE.first()?)?;
            continue;
        };
        if piece.kind() == PieceType::King {
            continue;
        }
        let base = unpromoted_piece_type(piece.kind());
        let kind = kind_number(base)?;
        bits.push_code(*BOARD_CODE.get(kind)?)?;
        if kind != GOLD {
            bits.push(u32::from(piece.kind() != base), 1)?;
        }
        bits.push(color_bit(piece.color()), 1)?;
        let count = left.get_mut(kind)?;
        *count = count.checked_sub(1)?;
    }

    for color in [Color::Black, Color::White] {
        let hand = position.hand(color);
        for (kind, piece_type) in HAND_ORDER {
            let held = u32::try_from(hand.count(piece_type)).ok()?;
            let (code, n) = *BOARD_CODE.get(kind)?;
            for _ in 0..held {
                bits.push(code >> 1, n - 1)?;
                if kind != GOLD {
                    bits.push(0, 1)?;
                }
                bits.push(color_bit(color), 1)?;
            }
            let count = left.get_mut(kind)?;
            *count = count.checked_sub(held)?;
        }
    }
    for (kind, _) in HAND_ORDER {
        let code = *BOX_CODE.get(kind)?;
        for _ in 0..*left.get(kind)? {
            bits.push_code(code)?;
            if kind != GOLD {
                bits.push(0, 1)?;
            }
        }
    }
    Some(bits.data)
}

fn color_bit(color: Color) -> u32 {
    u32::from(color == Color::White)
}
