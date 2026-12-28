//! 駒の動く方向。
//!
//! 上は1段目、左は9筋の方向を指す。先手から見ても後手から見ても変わらない。

use std::ops::Index;

use crate::color::Color;
use crate::piece::{Piece, PieceType};

/// 盤の上の方向。桂の跳ぶ方向を含む。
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
    /// 左上の桂の跳ぶ方向
    LeftUpKnight,
    /// 右上の桂の跳ぶ方向
    RightUpKnight,
    /// 左下の桂の跳ぶ方向
    LeftDownKnight,
    /// 右下の桂の跳ぶ方向
    RightDownKnight,
}

/// 全部の方向。[`Direction`] の宣言の順に並ぶ。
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

/// 反対の方向を返す。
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

/// 1つの方向に進める距離。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MoveType {
    /// 隣のマス目まで。桂は、跳んだ先のマス目まで
    Short,
    /// 駒に当たるまで
    Long,
}

pub(crate) const fn movement_table(piece: Piece) -> &'static [(Direction, MoveType)] {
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

/// 駒が動ける方向を返す。
pub fn movable_directions(piece: Piece) -> Vec<Direction> {
    movement_table(piece)
        .iter()
        .map(|&(direction, _)| direction)
        .collect()
}

/// 駒が `direction` に進める距離を返す。進めない方向なら `None` を返す。
pub fn resolve_move_type(piece: Piece, direction: Direction) -> Option<MoveType> {
    movement_table(piece)
        .iter()
        .find(|&&(movable, _)| movable == direction)
        .map(|&(_, move_type)| move_type)
}

/// 方向から座標の差を引く表の型。値は [`DIRECTION_TO_DELTA_MAP`] だけを使う。
#[derive(Debug, Clone, Copy)]
pub struct DirectionToDeltaMap;

/// 方向に1つ進んだときの座標の差 `(x, y)`。`DIRECTION_TO_DELTA_MAP[direction]` で引く。
///
/// `x` は右、`y` は下に進むと増える。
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

/// 座標の差から、方向と距離を求める。桂の跳ぶ先の距離は 1 とする。
///
/// 縦、横、斜め、桂の跳ぶ先のどれでもなければ `None` を返す。差が `(0, 0)` の場合も `None` を返す。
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

/// 方向の、縦の成分。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VDirection {
    /// 上
    Up,
    /// 縦に動かない
    None,
    /// 下
    Down,
}

/// 方向の、縦の成分を返す。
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

/// 方向の、横の成分。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HDirection {
    /// 左
    Left,
    /// 横に動かない
    None,
    /// 右
    Right,
}

/// 方向の、横の成分を返す。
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
