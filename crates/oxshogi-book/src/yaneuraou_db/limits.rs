//! テキスト定跡を読むときの上限。
//!
//! ファイルの大きさは制限しない。渡された `Read` からは、読む前に大きさが分からないことがあるため、呼び出し側で制限する。

/// 1行の長さの上限の既定値。単位はバイト。局面と指し手の行は短く、長くなるのは注記の行だけ。
pub const DEFAULT_MAX_LINE_BYTES: usize = 4 * 1024;

/// 展開した後の大きさの見積もりの、上限の既定値。単位はバイト。
///
/// 無償で配布されている最大の定跡 `user_book1.db`（2,252,118 局面、16,097,817 手）の見積もりは約 3.3 GB で、その約2倍に当たる。
/// 定跡は版が上がると大きくなるため、余裕を持たせている。
pub const DEFAULT_MAX_EXPANDED_BYTES: u64 = 7 * 1024 * 1024 * 1024;

/// 1局面あたりの見積もり。単位はバイト。
///
/// obs-shogi で `HashMap` の拡張の直後に測ったピークは 311 バイト（正規化した後の 62 字の鍵）。実物の鍵は 76 字前後なので、
/// 16 バイト増やして 330 とした。さらに、手数（[`crate::BookEntry::ply`]、8 バイト）と、`HashMap` の空き（要素の数の
/// 最大2倍）の分として 20 を足した。この 20 は型の大きさからの見積もりで、測っていない。
pub(crate) const BYTES_PER_POSITION: u64 = 350;

/// 候補手1つあたりの見積もり。単位はバイト。obs-shogi で、応手の付いた指し手を `Vec` の拡張の直後に測った値は 157 バイト。
pub(crate) const BYTES_PER_MOVE: u64 = 160;

/// テキスト定跡を読むときの上限。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DbLimits {
    /// 1行の長さの上限。単位はバイト。注記以外の行が超えると [`crate::InvalidDbLineError::TooLong`] になる。
    pub max_line_bytes: usize,
    /// 展開した後の大きさの見積もりの上限。単位はバイト。局面と指し手の数から見積もり、超えると
    /// [`crate::BookError::TooLarge`] になる。[`crate::SortedYaneuraouDb`] では、引いた1局面の候補手に適用する。
    pub max_expanded_bytes: u64,
}

impl Default for DbLimits {
    fn default() -> Self {
        Self {
            max_line_bytes: DEFAULT_MAX_LINE_BYTES,
            max_expanded_bytes: DEFAULT_MAX_EXPANDED_BYTES,
        }
    }
}

impl DbLimits {
    pub(crate) fn fits(&self, positions: u64, moves: u64) -> bool {
        fits_expanded(self.max_expanded_bytes, positions, moves)
    }
}

pub(crate) fn fits_expanded(max_expanded_bytes: u64, positions: u64, moves: u64) -> bool {
    positions
        .saturating_mul(BYTES_PER_POSITION)
        .saturating_add(moves.saturating_mul(BYTES_PER_MOVE))
        <= max_expanded_bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL_BOOK_POSITIONS: u64 = 2_252_118;
    const REAL_BOOK_MOVES: u64 = 16_097_817;

    // 既定の上限が、実在する最大の定跡の2倍を下回らないことを、コンパイル時に検査する。
    const _: () = assert!(
        (REAL_BOOK_POSITIONS * BYTES_PER_POSITION + REAL_BOOK_MOVES * BYTES_PER_MOVE) * 2
            < DEFAULT_MAX_EXPANDED_BYTES
    );

    #[test]
    fn the_estimate_counts_positions_and_moves() {
        let limits = DbLimits {
            max_line_bytes: DEFAULT_MAX_LINE_BYTES,
            max_expanded_bytes: BYTES_PER_POSITION + BYTES_PER_MOVE,
        };
        assert!(limits.fits(1, 1));
        assert!(!limits.fits(1, 2));
        assert!(!limits.fits(2, 0));
        assert!(!limits.fits(u64::MAX, u64::MAX));
    }
}
