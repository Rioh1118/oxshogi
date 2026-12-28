//! 盤のマス目。

use std::fmt;

use crate::direction::{vector_to_direction_and_distance, Direction, DIRECTION_TO_DELTA_MAP};

const USI_RANKS: [char; 9] = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i'];

/// 盤のマス目。筋と段で表す。
///
/// 盤の外の筋と段も持てる。盤の中かどうかは [`Square::is_valid`] で判定する。
/// 座標の計算が `i32` の範囲を超えた場合は、panic せずに桁あふれした値になる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify)
)]
pub struct Square {
    file: i32,
    rank: i32,
}

impl Square {
    /// 盤の全部のマス目。[`Square::index`] の順に並ぶ。
    // `index` は配列の長さの 81 より小さい。
    #[allow(clippy::indexing_slicing)]
    pub const ALL: [Self; 81] = {
        let mut all = [Self::new(0, 0); 81];
        let mut index = 0;
        while index < 81 {
            all[index] = Self::from_index(index as i32);
            index += 1;
        }
        all
    };

    /// 筋と段から作る。盤の外の値も受け取る。
    pub const fn new(file: i32, rank: i32) -> Self {
        Self { file, rank }
    }

    /// 筋。盤の中では、右から 1〜9。
    pub const fn file(self) -> i32 {
        self.file
    }

    /// 筋を変更する。
    pub fn set_file(&mut self, file: i32) {
        self.file = file;
    }

    /// 段。盤の中では、上から 1〜9。
    pub const fn rank(self) -> i32 {
        self.rank
    }

    /// 段を変更する。
    pub fn set_rank(&mut self, rank: i32) {
        self.rank = rank;
    }

    /// 左端の9筋を 0 とする、横の座標。
    pub const fn x(self) -> i32 {
        9_i32.wrapping_sub(self.file)
    }

    /// 上端の1段目を 0 とする、縦の座標。
    pub const fn y(self) -> i32 {
        self.rank.wrapping_sub(1)
    }

    /// 9一を 0、8一を 1、1九を 80 とする番号。
    ///
    /// 盤の外のマス目の番号が 0〜80 に入ることがある。
    pub const fn index(self) -> i32 {
        self.y().wrapping_mul(9).wrapping_add(self.x())
    }

    /// 盤を 180 度回したときに重なるマス目を返す。
    pub const fn opposite(self) -> Self {
        Self::new(
            10_i32.wrapping_sub(self.file),
            10_i32.wrapping_sub(self.rank),
        )
    }

    /// `direction` に1つ進んだマス目を返す。桂の方向なら、跳んだ先を返す。盤の外にも出る。
    pub fn neighbor(self, direction: Direction) -> Self {
        let (dx, dy) = DIRECTION_TO_DELTA_MAP[direction];
        self.neighbor_by_offset(dx, dy)
    }

    /// 座標の差だけ離れたマス目を返す。`dx` は右、`dy` は下に進むと増える。盤の外にも出る。
    pub const fn neighbor_by_offset(self, dx: i32, dy: i32) -> Self {
        Self::new(self.file.wrapping_sub(dx), self.rank.wrapping_add(dy))
    }

    /// `square` への方向を返す。
    ///
    /// 縦、横、斜め、桂の跳ぶ先のどれでもなければ `None` を返す。同じマス目の場合も `None` を返す。
    pub const fn direction_to(self, square: Self) -> Option<Direction> {
        match vector_to_direction_and_distance(
            square.x().wrapping_sub(self.x()),
            square.y().wrapping_sub(self.y()),
        ) {
            Some((direction, _)) => Some(direction),
            None => None,
        }
    }

    /// 盤の中なら真を返す。
    pub const fn is_valid(self) -> bool {
        1 <= self.file && self.file <= 9 && 1 <= self.rank && self.rank <= 9
    }

    /// [`Square::x`] と [`Square::y`] の座標から作る。
    pub const fn from_xy(x: i32, y: i32) -> Self {
        Self::new(9_i32.wrapping_sub(x), y.wrapping_add(1))
    }

    /// [`Square::index`] の番号から作る。
    pub const fn from_index(index: i32) -> Self {
        Self::new(9 - index % 9, (index / 9) + 1)
    }

    /// USI の表記（`7g`）を返す。
    ///
    /// 段が盤の外なら `NaN` を返す。筋が盤の外なら、その数をそのまま書く（`10a`）。
    pub fn usi(self) -> String {
        let mut usi = String::with_capacity(2);
        let _ = self.write_usi(&mut usi);
        usi
    }

    pub(crate) fn write_usi(self, out: &mut impl fmt::Write) -> fmt::Result {
        match usize::try_from(self.rank.wrapping_sub(1))
            .ok()
            .and_then(|index| USI_RANKS.get(index))
        {
            Some(&rank) => {
                write!(out, "{}", self.file)?;
                out.write_char(rank)
            }
            None => out.write_str("NaN"),
        }
    }

    /// USI の表記を読む。3文字目以降は無視する。読めなければ `None` を返す。
    pub fn from_usi(usi: &str) -> Option<Self> {
        let mut chars = usi.chars();
        let file = chars.next()?.to_digit(10).filter(|&file| file >= 1)?;
        let rank = chars.next()?;
        let rank = USI_RANKS.iter().position(|&usi_rank| usi_rank == rank)?;
        Some(Self::new(file as i32, rank as i32 + 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::direction::DIRECTIONS;

    const EXTREMES: [i32; 4] = [i32::MIN, i32::MIN + 1, i32::MAX - 1, i32::MAX];

    #[test]
    fn coordinates_at_the_ends_of_i32_wrap_around_without_panicking() {
        for file in EXTREMES {
            for rank in EXTREMES {
                let square = Square::new(file, rank);
                let _ = (square.x(), square.y(), square.index(), square.opposite());
                let _ = (square.usi(), square.is_valid());
                for direction in DIRECTIONS {
                    let _ = square.neighbor(direction);
                }
                for offset in EXTREMES {
                    let _ = square.neighbor_by_offset(offset, offset);
                    let _ = square.direction_to(Square::new(offset, offset));
                }
                let _ = (Square::from_xy(file, rank), Square::from_index(file));
            }
        }
        assert_eq!(Square::new(i32::MIN, 1).x(), 9_i32.wrapping_sub(i32::MIN));
    }

    #[test]
    fn the_usi_of_a_rank_outside_the_board_is_the_string_nan() {
        for rank in [0, 10, -1] {
            assert_eq!(Square::new(1, rank).usi(), "NaN", "{rank}");
        }
        assert_eq!(Square::new(10, 1).usi(), "10a");
    }

    #[test]
    fn a_square_that_is_not_in_any_direction_gives_none() {
        let center = Square::new(5, 5);
        assert_eq!(center.direction_to(center), None);
        assert_eq!(center.direction_to(Square::new(3, 4)), None);
        assert_eq!(
            crate::direction::vector_to_direction_and_distance(2, 3),
            None
        );
    }
}
