//! 駒が動く向き。
//!
//! 向きは先手から見た盤の上下左右で、`x` は右（1筋の側）、`y` は下（9段目の側）に増える
//! （[`Square::x`](crate::square::Square::x)、[`Square::y`](crate::square::Square::y) と同じ）。

use std::ops::Index;

use crate::color::Color;
use crate::piece::{Piece, PieceType};

/// 隣の升への向き。桂馬の跳ぶ向きを含む。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    /// 上
    Up,
    /// 下
    Down,
    /// 左
    Left,
    /// 右
    Right,
    /// 左上
    LeftUp,
    /// 右上
    RightUp,
    /// 左下
    LeftDown,
    /// 右下
    RightDown,
    /// 桂馬で左上へ跳ぶ
    LeftUpKnight,
    /// 桂馬で右上へ跳ぶ
    RightUpKnight,
    /// 桂馬で左下へ跳ぶ
    LeftDownKnight,
    /// 桂馬で右下へ跳ぶ
    RightDownKnight,
}

/// 向きの全部。並びは [`Direction`] の値の順。
pub const DIRECTIONS: [Direction; 12] = [
    Direction::Up,
    Direction::Down,
    Direction::Left,
    Direction::Right,
    Direction::LeftUp,
    Direction::RightUp,
    Direction::LeftDown,
    Direction::RightDown,
    Direction::LeftUpKnight,
    Direction::RightUpKnight,
    Direction::LeftDownKnight,
    Direction::RightDownKnight,
];

/// 反対の向きを返す。
pub const fn reverse_direction(direction: Direction) -> Direction {
    match direction {
        Direction::Up => Direction::Down,
        Direction::Down => Direction::Up,
        Direction::Left => Direction::Right,
        Direction::Right => Direction::Left,
        Direction::LeftUp => Direction::RightDown,
        Direction::RightUp => Direction::LeftDown,
        Direction::LeftDown => Direction::RightUp,
        Direction::RightDown => Direction::LeftUp,
        Direction::LeftUpKnight => Direction::RightDownKnight,
        Direction::RightUpKnight => Direction::LeftDownKnight,
        Direction::LeftDownKnight => Direction::RightUpKnight,
        Direction::RightDownKnight => Direction::LeftUpKnight,
    }
}

/// 駒がその向きに動ける升の数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MoveType {
    /// 隣の1升だけ
    Short,
    /// 何升でも
    Long,
}

/// 駒の動ける向きと升の数。並びは tsshogi の表の順で、[`movable_directions`] はこの順に返す。
///
/// 後手の表は先手の表の向きを上下に返したものだが、並びは駒ごとに tsshogi の表に合わせて書く（玉は先手と同じ並び）。
const fn movement_table(piece: Piece) -> &'static [(Direction, MoveType)] {
    use Direction::{
        Down, Left, LeftDown, LeftDownKnight, LeftUp, LeftUpKnight, Right, RightDown,
        RightDownKnight, RightUp, RightUpKnight, Up,
    };
    use MoveType::{Long, Short};
    const BLACK_GOLD: &[(Direction, MoveType)] = &[
        (LeftUp, Short),
        (Up, Short),
        (RightUp, Short),
        (Left, Short),
        (Right, Short),
        (Down, Short),
    ];
    const WHITE_GOLD: &[(Direction, MoveType)] = &[
        (LeftDown, Short),
        (Down, Short),
        (RightDown, Short),
        (Left, Short),
        (Right, Short),
        (Up, Short),
    ];
    const KING: &[(Direction, MoveType)] = &[
        (LeftDown, Short),
        (RightDown, Short),
        (LeftUp, Short),
        (RightUp, Short),
        (Down, Short),
        (Left, Short),
        (Right, Short),
        (Up, Short),
    ];
    match (piece.color(), piece.kind()) {
        (Color::Black, PieceType::Pawn) => &[(Up, Short)],
        (Color::Black, PieceType::Lance) => &[(Up, Long)],
        (Color::Black, PieceType::Knight) => &[(LeftUpKnight, Short), (RightUpKnight, Short)],
        (Color::Black, PieceType::Silver) => &[
            (LeftUp, Short),
            (Up, Short),
            (RightUp, Short),
            (LeftDown, Short),
            (RightDown, Short),
        ],
        (Color::Black, PieceType::Bishop) => &[
            (LeftUp, Long),
            (RightUp, Long),
            (LeftDown, Long),
            (RightDown, Long),
        ],
        (Color::Black, PieceType::Rook) => &[(Up, Long), (Left, Long), (Right, Long), (Down, Long)],
        (Color::Black, PieceType::Horse) => &[
            (LeftUp, Long),
            (RightUp, Long),
            (LeftDown, Long),
            (RightDown, Long),
            (Up, Short),
            (Left, Short),
            (Right, Short),
            (Down, Short),
        ],
        (Color::Black, PieceType::Dragon) => &[
            (Up, Long),
            (Left, Long),
            (Right, Long),
            (Down, Long),
            (LeftUp, Short),
            (RightUp, Short),
            (LeftDown, Short),
            (RightDown, Short),
        ],
        (
            Color::Black,
            PieceType::Gold
            | PieceType::PromPawn
            | PieceType::PromLance
            | PieceType::PromKnight
            | PieceType::PromSilver,
        ) => BLACK_GOLD,
        (Color::White, PieceType::Pawn) => &[(Down, Short)],
        (Color::White, PieceType::Lance) => &[(Down, Long)],
        (Color::White, PieceType::Knight) => &[(LeftDownKnight, Short), (RightDownKnight, Short)],
        (Color::White, PieceType::Silver) => &[
            (LeftDown, Short),
            (Down, Short),
            (RightDown, Short),
            (LeftUp, Short),
            (RightUp, Short),
        ],
        (Color::White, PieceType::Bishop) => &[
            (LeftDown, Long),
            (RightDown, Long),
            (LeftUp, Long),
            (RightUp, Long),
        ],
        (Color::White, PieceType::Rook) => &[(Down, Long), (Left, Long), (Right, Long), (Up, Long)],
        (Color::White, PieceType::Horse) => &[
            (LeftDown, Long),
            (RightDown, Long),
            (LeftUp, Long),
            (RightUp, Long),
            (Down, Short),
            (Left, Short),
            (Right, Short),
            (Up, Short),
        ],
        (Color::White, PieceType::Dragon) => &[
            (Down, Long),
            (Left, Long),
            (Right, Long),
            (Up, Long),
            (LeftDown, Short),
            (RightDown, Short),
            (LeftUp, Short),
            (RightUp, Short),
        ],
        (
            Color::White,
            PieceType::Gold
            | PieceType::PromPawn
            | PieceType::PromLance
            | PieceType::PromKnight
            | PieceType::PromSilver,
        ) => WHITE_GOLD,
        (_, PieceType::King) => KING,
    }
}

/// 駒が動ける向きを返す。並びは tsshogi と同じ。
pub fn movable_directions(piece: Piece) -> Vec<Direction> {
    movement_table(piece)
        .iter()
        .map(|&(direction, _)| direction)
        .collect()
}

/// 駒が `direction` の向きに何升動けるかを返す。その向きに動けなければ `None`。
pub fn resolve_move_type(piece: Piece, direction: Direction) -> Option<MoveType> {
    movement_table(piece)
        .iter()
        .find(|&&(movable, _)| movable == direction)
        .map(|&(_, move_type)| move_type)
}

/// 向きごとの1升ぶんの座標の差 `(x, y)`。[`DIRECTION_TO_DELTA_MAP`] の型。
///
/// tsshogi の `directionToDeltaMap[direction]` と同じく、`DIRECTION_TO_DELTA_MAP[direction]` で引く。
#[derive(Debug, Clone, Copy)]
pub struct DirectionToDeltaMap;

/// 向きごとの1升ぶんの座標の差 `(x, y)`。`DIRECTION_TO_DELTA_MAP[Direction::Up]` は `(0, -1)`。
pub const DIRECTION_TO_DELTA_MAP: DirectionToDeltaMap = DirectionToDeltaMap;

impl Index<Direction> for DirectionToDeltaMap {
    type Output = (i32, i32);

    fn index(&self, direction: Direction) -> &(i32, i32) {
        match direction {
            Direction::Up => &(0, -1),
            Direction::Down => &(0, 1),
            Direction::Left => &(-1, 0),
            Direction::Right => &(1, 0),
            Direction::LeftUp => &(-1, -1),
            Direction::RightUp => &(1, -1),
            Direction::LeftDown => &(-1, 1),
            Direction::RightDown => &(1, 1),
            Direction::LeftUpKnight => &(-1, -2),
            Direction::RightUpKnight => &(1, -2),
            Direction::LeftDownKnight => &(-1, 2),
            Direction::RightDownKnight => &(1, 2),
        }
    }
}

/// 座標の差 `(x, y)` を、向きと升の数にする。
///
/// 縦・横・斜めの線の上か、桂馬の跳ぶ先なら `Some((向き, 升の数))` を返す。桂馬の升の数は 1。
/// それ以外と `(0, 0)` は `None` を返す。
pub const fn vector_to_direction_and_distance(x: i32, y: i32) -> Option<(Direction, u32)> {
    match (x, y) {
        (1, -2) => return Some((Direction::RightUpKnight, 1)),
        (-1, -2) => return Some((Direction::LeftUpKnight, 1)),
        (1, 2) => return Some((Direction::RightDownKnight, 1)),
        (-1, 2) => return Some((Direction::LeftDownKnight, 1)),
        _ => {}
    }
    if x != 0 && y != 0 && x.unsigned_abs() != y.unsigned_abs() {
        return None;
    }
    let direction = match (x.signum(), y.signum()) {
        (-1, -1) => Direction::LeftUp,
        (0, -1) => Direction::Up,
        (1, -1) => Direction::RightUp,
        (-1, 0) => Direction::Left,
        (1, 0) => Direction::Right,
        (-1, 1) => Direction::LeftDown,
        (0, 1) => Direction::Down,
        (1, 1) => Direction::RightDown,
        _ => return None,
    };
    let distance = if y != 0 {
        y.unsigned_abs()
    } else {
        x.unsigned_abs()
    };
    Some((direction, distance))
}

/// 向きの上下の成分。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VDirection {
    /// 上
    Up,
    /// 上下に動かない
    None,
    /// 下
    Down,
}

/// 向きの上下の成分を返す。
pub const fn direction_to_v_direction(direction: Direction) -> VDirection {
    match direction {
        Direction::Up
        | Direction::LeftUp
        | Direction::RightUp
        | Direction::LeftUpKnight
        | Direction::RightUpKnight => VDirection::Up,
        Direction::Down
        | Direction::LeftDown
        | Direction::RightDown
        | Direction::LeftDownKnight
        | Direction::RightDownKnight => VDirection::Down,
        Direction::Left | Direction::Right => VDirection::None,
    }
}

/// 向きの左右の成分。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HDirection {
    /// 左
    Left,
    /// 左右に動かない
    None,
    /// 右
    Right,
}

/// 向きの左右の成分を返す。
pub const fn direction_to_h_direction(direction: Direction) -> HDirection {
    match direction {
        Direction::Left
        | Direction::LeftUp
        | Direction::LeftDown
        | Direction::LeftUpKnight
        | Direction::LeftDownKnight => HDirection::Left,
        Direction::Right
        | Direction::RightUp
        | Direction::RightDown
        | Direction::RightUpKnight
        | Direction::RightDownKnight => HDirection::Right,
        Direction::Up | Direction::Down => HDirection::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vectors_at_the_ends_of_i32_do_not_panic() {
        for x in [i32::MIN, i32::MAX, 0] {
            for y in [i32::MIN, i32::MAX, 0] {
                let _ = vector_to_direction_and_distance(x, y);
            }
        }
        assert_eq!(
            vector_to_direction_and_distance(i32::MIN, i32::MIN),
            Some((Direction::LeftUp, 2_147_483_648))
        );
    }
}
