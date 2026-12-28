//! 手を続けて加えるときに、開始局面から指し直さないための局面の記憶。

use std::collections::VecDeque;

use super::NodeId;
use crate::position::Position;

/// 1本の手順の上のノードと、その局面。手数の順に並ぶ。
///
/// 最近の `RECENT_POSITIONS` 個は全部持ち、それより前は `KEPT_PLY_INTERVAL` 手ごとに1つだけ持つ。
/// 局面は、開始局面から指し進めたものだけを入れる。合法手でない手を `undo_move` で戻すと、元と異なる局面になることがある。
#[derive(Debug, Default)]
pub(super) struct KnownPositions {
    spaced: Vec<KnownPosition>,
    recent: VecDeque<KnownPosition>,
}

const RECENT_POSITIONS: usize = 16;

// 全部の手数で持つと、読んだ棋譜がノードの約3倍のメモリを使う。
const KEPT_PLY_INTERVAL: usize = 16;

#[derive(Debug, Clone)]
struct KnownPosition {
    ply: usize,
    node: NodeId,
    position: Position,
}

// 棋譜の複製を軽くするため、最後の1つだけを写す。なくなった局面は、必要なときに指し直して求める。
impl Clone for KnownPositions {
    fn clone(&self) -> Self {
        Self {
            spaced: Vec::new(),
            recent: self.recent.back().cloned().into_iter().collect(),
        }
    }
}

impl KnownPositions {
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

    /// 局面を記憶する。`ply` 以降の、別の手順の局面は捨てる。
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
