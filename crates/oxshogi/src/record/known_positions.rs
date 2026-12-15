//! 手を足すときに、開始局面から指し直さずに済ませるために覚えておく局面。

use std::collections::VecDeque;

use super::NodeId;
use crate::position::Position;

/// 覚えておいた、直前に足したノードとその祖先の局面。祖先は、近い方から [`RECENT_POSITIONS`] 個と、それより手前の
/// 手数が [`KEPT_PLY_INTERVAL`] の倍数のものを覚える。
///
/// 局面は、どれも開始局面から記録された手を確認せずに指した局面（R-RULE-002）と同じ。戻して（`undo_move`）作った
/// 局面は入れない。確認せずに指した手では、戻した局面が指す前と違うことがある。
///
/// 複製（`clone`）は直前に足したノードの局面だけを写す。版の複製は手の数によらず安い（`Record` の約束）。
#[derive(Debug, Default)]
pub(super) struct KnownPositions {
    // どちらも手数の小さい順で、`spaced` の手数は全部 `recent` より小さい。
    spaced: Vec<KnownPosition>,
    recent: VecDeque<KnownPosition>,
}

/// 直前に足したノードから、全部の祖先の局面を覚える数。棋譜の分岐は、次の手を兄弟より先にした深さ優先の順（[`super::Record::iter`]）に
/// 並ぶことが多く、本譜の後は深い分岐点から読むので、分岐点の多くはここに当たる。
const RECENT_POSITIONS: usize = 16;

/// それより手前の祖先の局面を覚える手数の間隔。全部の手数で覚えると、読んだ棋譜が手ごとに局面を1つずつ持ち続け、
/// ノードの3倍のメモリになる。間の手数の祖先へ足すときは、覚えた祖先から 15 手まで指し直す。
const KEPT_PLY_INTERVAL: usize = 16;

#[derive(Debug, Clone)]
struct KnownPosition {
    ply: usize,
    node: NodeId,
    position: Position,
}

impl Clone for KnownPositions {
    fn clone(&self) -> Self {
        Self {
            spaced: Vec::new(),
            recent: self.recent.back().cloned().into_iter().collect(),
        }
    }
}

impl KnownPositions {
    /// 手数 `ply` のノード `node` の局面。覚えていなければ `None`。
    pub(super) fn get(&self, ply: usize, node: NodeId) -> Option<&Position> {
        let found = match self.recent.binary_search_by_key(&ply, |known| known.ply) {
            Ok(at) => self.recent.get(at),
            Err(_) => self
                .spaced
                .binary_search_by_key(&ply, |known| known.ply)
                .ok()
                .and_then(|at| self.spaced.get(at)),
        }?;
        (found.node == node).then_some(&found.position)
    }

    /// 手数 `ply` のノード `node` の局面 `position` を覚える。手数 `ply` から後に覚えていた局面は捨てる。
    pub(super) fn keep(&mut self, ply: usize, node: NodeId, position: Position) {
        while self.recent.back().is_some_and(|known| known.ply >= ply) {
            self.recent.pop_back();
        }
        while self.spaced.last().is_some_and(|known| known.ply >= ply) {
            self.spaced.pop();
        }
        self.recent.push_back(KnownPosition {
            ply,
            node,
            position,
        });
        if self.recent.len() > RECENT_POSITIONS {
            if let Some(oldest) = self.recent.pop_front() {
                if oldest.ply % KEPT_PLY_INTERVAL == 0 {
                    self.spaced.push(oldest);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::Record;

    // 版の複製が手の数によらず安いことは、覚えた局面の複製が1つだけを写すことに頼る。
    #[test]
    fn a_clone_keeps_only_the_position_of_the_deepest_node() {
        let record = Record::default();
        let root = record.first().id();
        let mut known = KnownPositions::default();
        for ply in 0..300 {
            known.keep(ply, root, Position::new());
        }
        let cloned = known.clone();
        assert_eq!(cloned.spaced.len() + cloned.recent.len(), 1);
        assert!(cloned.get(299, root).is_some());
        assert!(cloned.get(298, root).is_none());
    }

    // 長い手順を足し続けても、覚える局面は手数の 1/16 ほどに収まる。直前の 16 手は全部覚え、それより手前は 16 の倍数の
    // 手数だけを覚える。
    #[test]
    fn a_long_line_keeps_about_one_position_per_sixteen_plies() {
        let record = Record::default();
        let root = record.first().id();
        let mut known = KnownPositions::default();
        for ply in 0..1000 {
            known.keep(ply, root, Position::new());
        }
        let kept = known.spaced.len() + known.recent.len();
        assert!(kept <= 1000 / 16 + 16 + 1, "{kept}");
        assert!((984..1000).all(|ply| known.get(ply, root).is_some()));
        assert!(known.get(976, root).is_some());
        assert!(known.get(983, root).is_none());
    }

    // 深い方から分岐を足すと、分岐点はどれも覚えた局面に当たる。
    #[test]
    fn going_back_by_one_ply_keeps_the_recent_positions() {
        let record = Record::default();
        let root = record.first().id();
        let mut known = KnownPositions::default();
        for ply in 0..100 {
            known.keep(ply, root, Position::new());
        }
        for ply in (90..100).rev() {
            assert!(known.get(ply - 1, root).is_some(), "{ply}");
            known.keep(ply, root, Position::new());
        }
    }
}
