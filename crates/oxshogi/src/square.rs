//! 盤の升。
//!
//! 升は筋と段を整数のまま持ち、盤の外の升（隣を辿って出た先など）も表す。盤の中かは [`Square::is_valid`] で見る。
//! 座標の計算は、`i32` の端を越えると反対の端へ回る。tsshogi の数は `f64` なので、その範囲では結果が違う。

use crate::direction::{vector_to_direction_and_distance, Direction, DIRECTION_TO_DELTA_MAP};

/// 段の USI の文字。1段目が `a`。
const USI_RANKS: [char; 9] = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i'];

/// 盤の升。筋は右から 1〜9、段は上から 1〜9。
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
    /// 盤の升の全部。並びは [`Square::index`] の順（9一、8一、…、1九）。
    // 定数の計算なので、添字が外れればコンパイルが落ちる。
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

    /// `file` 筋 `rank` 段の升を作る。盤の外の値も受ける。
    pub const fn new(file: i32, rank: i32) -> Self {
        Self { file, rank }
    }

    /// 筋。
    pub const fn file(self) -> i32 {
        self.file
    }

    /// 筋を `file` に書き換える。
    pub fn set_file(&mut self, file: i32) {
        self.file = file;
    }

    /// 段。
    pub const fn rank(self) -> i32 {
        self.rank
    }

    /// 段を `rank` に書き換える。
    pub fn set_rank(&mut self, rank: i32) {
        self.rank = rank;
    }

    /// 9筋を 0 とし、1筋へ向かって増える座標。
    pub const fn x(self) -> i32 {
        9_i32.wrapping_sub(self.file)
    }

    /// 1段目を 0 とし、9段目へ向かって増える座標。
    pub const fn y(self) -> i32 {
        self.rank.wrapping_sub(1)
    }

    /// 盤の升の番号。9一が 0、8一が 1、…、1九が 80。盤の外の升は 0〜80 の外の値になりうる。
    pub const fn index(self) -> i32 {
        self.y().wrapping_mul(9).wrapping_add(self.x())
    }

    /// 先手と後手を入れ替えた升（盤を 180 度回した升）を返す。
    pub const fn opposite(self) -> Self {
        Self::new(
            10_i32.wrapping_sub(self.file),
            10_i32.wrapping_sub(self.rank),
        )
    }

    /// `direction` の向きの隣の升を返す。桂馬の向きは跳ぶ先の升。盤の外でも返す。
    pub fn neighbor(self, direction: Direction) -> Self {
        let (dx, dy) = DIRECTION_TO_DELTA_MAP[direction];
        self.neighbor_by_offset(dx, dy)
    }

    /// 座標の差 `(dx, dy)` だけ離れた升を返す。`dx` は [`Square::x`]、`dy` は [`Square::y`] の向き。盤の外でも返す。
    pub const fn neighbor_by_offset(self, dx: i32, dy: i32) -> Self {
        Self::new(self.file.wrapping_sub(dx), self.rank.wrapping_add(dy))
    }

    /// `square` への向きを返す。縦・横・斜めの線の上にも桂馬の跳ぶ先にも無いとき、同じ升のときは `None`。
    ///
    /// tsshogi はこのとき空の文字列を返す。
    pub const fn direction_to(self, square: Self) -> Option<Direction> {
        match vector_to_direction_and_distance(
            square.x().wrapping_sub(self.x()),
            square.y().wrapping_sub(self.y()),
        ) {
            Some((direction, _)) => Some(direction),
            None => None,
        }
    }

    /// 盤の中の升なら真を返す。
    pub const fn is_valid(self) -> bool {
        1 <= self.file && self.file <= 9 && 1 <= self.rank && self.rank <= 9
    }

    /// 座標 `(x, y)` の升を返す。[`Square::x`] と [`Square::y`] の逆。
    pub const fn from_xy(x: i32, y: i32) -> Self {
        Self::new(9_i32.wrapping_sub(x), y.wrapping_add(1))
    }

    /// 番号 `index` の升を返す。[`Square::index`] の逆で、0〜80 の外の値は盤の外の升になりうる。
    pub const fn from_index(index: i32) -> Self {
        Self::new(9 - index % 9, (index / 9) + 1)
    }

    /// SFEN の升の文字列。[`Square::usi`] と同じ。
    #[deprecated(note = "tsshogi 2.3.4 で非推奨。`Square::usi` を使う")]
    pub fn sfen(self) -> String {
        self.usi()
    }

    /// USI の升の文字列（`7g` など）。筋の数と段の文字を続ける。
    ///
    /// 盤の外の筋はその数を書く（`10a`）。盤の外の段では、tsshogi が数の NaN を返すのに合わせて `NaN` を返す。
    pub fn usi(self) -> String {
        match usize::try_from(self.rank.wrapping_sub(1))
            .ok()
            .and_then(|index| USI_RANKS.get(index))
        {
            Some(rank) => format!("{}{rank}", self.file),
            None => "NaN".to_owned(),
        }
    }

    /// SFEN の升の文字列を読む。[`Square::from_usi`] と同じ。
    #[deprecated(note = "tsshogi 2.3.4 で非推奨。`Square::from_usi` を使う")]
    pub fn parse_sfen_square(sfen: &str) -> Option<Self> {
        Self::from_usi(sfen)
    }

    /// USI の升の文字列を読む。先頭の2文字が筋の数（`1`〜`9`）と段の文字（`a`〜`i`）でなければ `None`。
    ///
    /// 3文字目から先は見ない。`7g7f` は 7七 になる。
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

    // DIFF-006: tsshogi は座標を `f64` で持つので回らない。Rust は端で panic せずに回る。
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

    // DIFF-004: tsshogi は盤の外の段で数の NaN を返す。Rust の `String` は数を持てないので、文字列の `NaN` を返す。
    #[test]
    fn the_usi_of_a_rank_outside_the_board_is_the_string_nan() {
        for rank in [0, 10, -1] {
            assert_eq!(Square::new(1, rank).usi(), "NaN", "{rank}");
        }
        assert_eq!(Square::new(10, 1).usi(), "10a");
    }

    // DIFF-005: tsshogi は向きの代わりに空の文字列を返す。`Direction` に空の値を足さず、`None` で返す。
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
