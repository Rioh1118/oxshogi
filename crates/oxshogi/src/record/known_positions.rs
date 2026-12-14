//! 手を足すときに、開始局面から指し直さずに済ませるために覚えておく局面。

use super::NodeId;
use crate::position::Position;

/// 覚えておいた、直前に足したノードとその祖先の局面。手数ごとに1つのノードを持つ。
///
/// 局面は、どれも開始局面から記録された手を確認せずに指した局面（R-RULE-002）と同じ。戻して（`undo_move`）作った
/// 局面は入れない。確認せずに指した手では、戻した局面が指す前と違うことがある。
///
/// 複製（`clone`）は直前に足したノードの局面だけを写す。版の複製は手の数によらず安い（`Record` の約束）。
#[derive(Debug, Default)]
pub(super) struct KnownPositions {
    // `line[i]` は手数 `first_ply + i` のノードと局面。
    first_ply: usize,
    line: Vec<(NodeId, Position)>,
}

impl Clone for KnownPositions {
    fn clone(&self) -> Self {
        match self.line.last() {
            None => Self::default(),
            Some(last) => Self {
                first_ply: self.first_ply + self.line.len() - 1,
                line: vec![last.clone()],
            },
        }
    }
}

impl KnownPositions {
    /// 手数 `ply` のノード `node` の局面。覚えていなければ `None`。
    pub(super) fn get(&self, ply: usize, node: NodeId) -> Option<&Position> {
        let (known, position) = self.line.get(ply.checked_sub(self.first_ply)?)?;
        (*known == node).then_some(position)
    }

    /// 手数 `ply` のノード `node` の局面 `position` を覚える。手数 `ply` から後に覚えていた局面は捨てる。手前に覚えていない
    /// 手数が挟まるなら、`node` の局面だけを覚える。
    pub(super) fn keep(&mut self, ply: usize, node: NodeId, position: Position) {
        match ply.checked_sub(self.first_ply) {
            Some(at) if at <= self.line.len() => self.line.truncate(at),
            _ => {
                self.first_ply = ply;
                self.line.clear();
            }
        }
        self.line.push((node, position));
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
        assert_eq!(cloned.line.len(), 1);
        assert!(cloned.get(299, root).is_some());
        assert!(cloned.get(298, root).is_none());
    }
}
