//! テキスト定跡を読むときの上限。
//!
//! 1行の長さと、展開した後の大きさの見積もりの2つを読み手が当てる。ファイルの大きさの上限は、読む前に大きさを
//! 知っている呼び出し側が当てる（渡された読み手からは、先に大きさが分からないことがある）。

/// 1行の長さの既定の上限（バイト）。局面の行も指し手の行も短く、長くなるのは注記だけ。
pub const DEFAULT_MAX_LINE_BYTES: usize = 4 * 1024;

/// 展開した後の大きさの見積もりの既定の上限（バイト）。
///
/// 配布されている最大の無償定跡 `user_book1.db`（2,252,118 局面、16,097,817 手）の見積もりが約 3.3 GB で、その2倍を取った。
/// 実物に近い値を置くと、版が重なったときに開けなくなる。
pub const DEFAULT_MAX_EXPANDED_BYTES: u64 = 7 * 1024 * 1024 * 1024;

/// 局面1つあたりの見積もり（バイト）。obs-shogi が `HashMap` の拡張の直後のピークで測った 311 バイト（正規化した後の
/// 62 字の鍵）に、実物の 76 字前後の鍵で増える 16 バイトを足して 330 とした。ここでは局面ごとに手数
/// （[`crate::BookEntry::ply`]、8 バイト）も持ち、`HashMap` の空きの升（要素の数の最大2倍）にも乗るので、20 を足した。
/// 足した 20 は型の大きさからの見積もりで、測っていない。
pub(crate) const BYTES_PER_POSITION: u64 = 350;

/// 指し手1つあたりの見積もり（バイト）。obs-shogi が応手の付いた指し手で、`Vec` の拡張の直後に測った 157 バイトから。
pub(crate) const BYTES_PER_MOVE: u64 = 160;

/// テキスト定跡を読むときの上限。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DbLimits {
    /// 1行の長さの上限（バイト）。注記でない行が超えたら [`crate::InvalidDbLineError::TooLong`]。注記は残りを読み捨てる。
    pub max_line_bytes: usize,
    /// 展開した後の大きさの見積もりの上限（バイト）。局面の数と指し手の数から見積もり、読みながら超えたら
    /// [`crate::BookError::TooLarge`]。[`crate::SortedYaneuraouDb`] では、1局面の候補手に当てる。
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
    /// 局面 `positions` 個と指し手 `moves` 個の見積もりが上限に収まれば真を返す。局面と指し手の両方を数える。片方だけだと、
    /// もう片方だけのファイル（`sfen` の行だけのファイルなど）が上限に当たらない。
    pub(crate) fn fits(&self, positions: u64, moves: u64) -> bool {
        fits_expanded(self.max_expanded_bytes, positions, moves)
    }
}

/// 局面 `positions` 個と指し手 `moves` 個を展開した見積もりが `max_expanded_bytes` に収まれば真を返す。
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

    /// 実在する最大の定跡の2倍が、既定の上限に収まる。上限を実物へ近づけたら、コンパイルで止まる。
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
