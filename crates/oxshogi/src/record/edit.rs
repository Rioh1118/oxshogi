//! 棋譜の木の編集。

use super::{Node, NodeId, Record, RecordCursor};
use crate::moves::MoveOrSpecialMove;
use crate::position::DoMoveOption;
use std::error::Error;
use std::fmt;

/// 棋譜を編集できない理由。この値を返すときは、棋譜とカーソルを変えない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RecordEditError {
    /// 指定したノードが棋譜にない。
    NodeNotFound,
    /// その局面で指せない手。
    InvalidMove,
    /// 入れ替える前の分岐がない。
    NoPreviousBranch,
    /// 入れ替える次の分岐がない。
    NoNextBranch,
    /// 削除する次の手がない。
    NoNextMove,
    /// ノードの数が `u32::MAX` を超える。
    TooManyNodes,
}

impl fmt::Display for RecordEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NodeNotFound => "棋譜にそのノードが無い",
            Self::InvalidMove => "その局面で指せない手",
            Self::NoPreviousBranch => "前の分岐が無い",
            Self::NoNextBranch => "次の分岐が無い",
            Self::NoNextMove => "次の手が無い",
            Self::TooManyNodes => "棋譜のノードが多すぎる",
        })
    }
}

impl Error for RecordEditError {}

impl Record {
    /// 今の手の次に手を加え、その手に進んで、その分岐を選ぶ。
    ///
    /// 同じ手が既にあれば、加えずに進む。今の手が特殊な指し手なら、その前のノードの次に加える。
    ///
    /// # Errors
    ///
    /// 今の手が棋譜にない場合、指せない手の場合、ノードの数が上限を超える場合に返す。
    pub fn append(
        &mut self,
        cursor: &mut RecordCursor,
        recorded_move: impl Into<MoveOrSpecialMove>,
        option: DoMoveOption,
    ) -> Result<(), RecordEditError> {
        let recorded_move = recorded_move.into();
        let current = self
            .node(cursor.current())
            .ok_or(RecordEditError::NodeNotFound)?;
        let parent = Self::append_parent(current);
        let mut after = cursor.position().clone();
        if let MoveOrSpecialMove::Move(played) = &recorded_move {
            if !after.do_move(*played, option) {
                return Err(RecordEditError::InvalidMove);
            }
        }
        let appended = self
            .insert_child(parent, recorded_move, &after)
            .ok_or(RecordEditError::TooManyNodes)?;
        cursor.enter_appended(self, appended);
        Ok(())
    }

    /// `node` と、次の分岐の順序を入れ替える。カーソルの今の手と、選んでいる分岐は変わらない。
    ///
    /// # Errors
    ///
    /// `node` が棋譜にない場合と、次の分岐がない場合に返す。
    pub fn swap_with_next_branch(
        &mut self,
        node: NodeId,
        cursor: &mut RecordCursor,
    ) -> Result<(), RecordEditError> {
        let next = self
            .node(node)
            .ok_or(RecordEditError::NodeNotFound)?
            .branch()
            .ok_or(RecordEditError::NoNextBranch)?
            .id();
        self.swap_with_previous_branch(next, cursor)
    }

    /// `node` と、前の分岐の順序を入れ替える。カーソルの今の手と、選んでいる分岐は変わらない。
    ///
    /// # Errors
    ///
    /// `node` が棋譜にない場合と、前の分岐がない場合に返す。
    pub fn swap_with_previous_branch(
        &mut self,
        node: NodeId,
        cursor: &mut RecordCursor,
    ) -> Result<(), RecordEditError> {
        let target = self.node(node).ok_or(RecordEditError::NodeNotFound)?;
        let parent = target.prev().ok_or(RecordEditError::NoPreviousBranch)?;
        let siblings: Vec<u32> = std::iter::successors(parent.next(), Node::branch)
            .map(|sibling| sibling.index)
            .collect();
        let at = siblings
            .iter()
            .position(|&sibling| sibling == target.index)
            .ok_or(RecordEditError::NodeNotFound)?;
        let pair = at
            .checked_sub(1)
            .and_then(|before| siblings.get(before))
            .copied()
            .ok_or(RecordEditError::NoPreviousBranch)?;
        let link_owner = at.checked_sub(2).and_then(|k| siblings.get(k)).copied();

        let mut edited = self.clone();
        edited
            .move_before(target.index, pair, link_owner.unwrap_or(parent.index))
            .ok_or(RecordEditError::NodeNotFound)?;
        cursor.keep_selection(parent);
        *self = edited;
        Ok(())
    }

    /// `target` を、直前の兄弟 `pair` の前に移す。`link_owner` は `pair` を指しているノード。
    fn move_before(&mut self, target: u32, pair: u32, link_owner: u32) -> Option<()> {
        let after_target = self.data(target)?.branch;
        self.data_mut(pair)?.branch = after_target;
        self.data_mut(target)?.branch = Some(pair);
        let owner = self.data_mut(link_owner)?;
        if owner.next == Some(pair) {
            owner.next = Some(target);
        } else {
            owner.branch = Some(target);
        }
        Some(())
    }

    /// 今の手と、その後の手を全部削除し、1手戻る。戻った局面では、最初の分岐を選ぶ。
    ///
    /// 今の手が最初のノードなら、後の手だけを削除する。
    ///
    /// # Errors
    ///
    /// 今の手が棋譜にない場合と、最初のノードの後に手がない場合に返す。
    pub fn remove_current_move(
        &mut self,
        cursor: &mut RecordCursor,
    ) -> Result<(), RecordEditError> {
        let current = self
            .node(cursor.current())
            .ok_or(RecordEditError::NodeNotFound)?;
        let at_start = current.prev().is_none();
        let before = self.clone();
        self.remove_node(cursor.current())?;
        if !at_start {
            cursor.go_back(&before);
        }
        Ok(())
    }

    /// `node` と、その後の手を全部削除する。
    ///
    /// 本譜の手を削除すると、次の分岐が本譜になる。`node` が最初のノードなら、後の手だけを削除する。
    /// カーソルの今の手が削除した手に含まれる場合は、[`RecordCursor::new`] で作り直す。
    ///
    /// # Errors
    ///
    /// `node` が棋譜にない場合と、最初のノードの後に手がない場合に返す。
    pub fn remove_node(&mut self, node: NodeId) -> Result<(), RecordEditError> {
        let target = self.node(node).ok_or(RecordEditError::NodeNotFound)?;
        if target.prev().is_none() {
            return self.remove_next_move(node);
        }
        let index = target.index;
        let mut edited = self.clone();
        edited
            .remove_subtree(index)
            .ok_or(RecordEditError::NodeNotFound)?;
        *self = edited;
        Ok(())
    }

    /// [`Record::remove_node`] が削除するノードの数を返す。`node` が棋譜になければ `None` を返す。
    pub fn count_subtree(&self, node: NodeId) -> Option<usize> {
        let target = self.node(node)?;
        let mut count = usize::from(target.prev().is_some());
        let mut pending: Vec<Node<'_>> =
            std::iter::successors(target.next(), Node::branch).collect();
        while let Some(at) = pending.pop() {
            count += 1;
            pending.extend(std::iter::successors(at.next(), Node::branch));
        }
        Some(count)
    }

    /// `node` の後の手を、全部の分岐について削除する。
    ///
    /// カーソルの今の手が削除した手に含まれる場合は、[`RecordCursor::new`] で作り直す。
    ///
    /// # Errors
    ///
    /// `node` が棋譜にない場合と、後の手がない場合に返す。
    pub fn remove_next_move(&mut self, node: NodeId) -> Result<(), RecordEditError> {
        let target = self.node(node).ok_or(RecordEditError::NodeNotFound)?;
        let first = target.next().ok_or(RecordEditError::NoNextMove)?;
        let index = target.index;
        let children: Vec<u32> = std::iter::successors(Some(first), Node::branch)
            .map(|child| child.index)
            .collect();
        let mut edited = self.clone();
        edited
            .data_mut(index)
            .ok_or(RecordEditError::NodeNotFound)?
            .next = None;
        for child in children {
            edited.clear_subtree(child);
        }
        *self = edited;
        Ok(())
    }

    fn remove_subtree(&mut self, index: u32) -> Option<()> {
        let data = self.data(index)?;
        let (parent, after) = (data.prev?, data.branch);
        let first = self.data(parent)?.next;
        if first == Some(index) {
            self.data_mut(parent)?.next = after;
        } else {
            let mut sibling = first;
            while let Some(at) = sibling {
                let next_sibling = self.data(at)?.branch;
                if next_sibling == Some(index) {
                    self.data_mut(at)?.branch = after;
                    break;
                }
                sibling = next_sibling;
            }
        }
        self.clear_subtree(index);
        Some(())
    }

    /// `root` とその後の手のデータを消す。
    ///
    /// 要素の位置を詰めると、残ったノードの位置が、`NodeId` と `prev`、`next`、`branch` の値に合わなくなるため、空のまま残す。
    fn clear_subtree(&mut self, root: u32) {
        let mut removed = Vec::new();
        // 再帰にすると、深い木でスタックがあふれる。
        let mut pending = vec![(root, false)];
        while let Some((index, with_siblings)) = pending.pop() {
            let Some(data) = self.data(index) else {
                continue;
            };
            if let Some(next) = data.next {
                pending.push((next, true));
            }
            if let Some(branch) = data.branch.filter(|_| with_siblings) {
                pending.push((branch, true));
            }
            removed.push(index);
        }
        for index in removed {
            if let Some(at) = index.checked_sub(1) {
                self.nodes.clear_slot(at as usize);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moves::{any_special_move, special_move, SpecialMove, SpecialMoveType};
    use crate::position::Position;
    use crate::record::RecordMetadata;

    const FORCED: DoMoveOption = DoMoveOption {
        ignore_validation: true,
    };
    const CHECKED: DoMoveOption = DoMoveOption {
        ignore_validation: false,
    };

    fn usi(record: &Record, at: NodeId, text: &str) -> MoveOrSpecialMove {
        let position = record.node(at).unwrap().position();
        position.create_move_by_usi(text).unwrap().into()
    }

    fn add(record: &mut Record, at: NodeId, text: &str) -> NodeId {
        let played = usi(record, at, text);
        record.append_after(at, played, FORCED).unwrap()
    }

    fn resign() -> SpecialMove {
        special_move(SpecialMoveType::Resign).into()
    }

    /// 開始局面 ─ 7g7f ─ 3c3d ─ 2g2f
    ///          │      ├ 8c8d ─ 2g2f
    ///          │      └ 4c4d
    ///          └ 2g2f
    struct Tree {
        record: Record,
        main: [NodeId; 3],
        side: [NodeId; 2],
        third: NodeId,
        other: NodeId,
    }

    fn tree() -> Tree {
        let mut record = Record::default();
        let root = record.first().id();
        let m1 = add(&mut record, root, "7g7f");
        let m2 = add(&mut record, m1, "3c3d");
        let m3 = add(&mut record, m2, "2g2f");
        let s2 = add(&mut record, m1, "8c8d");
        let s3 = add(&mut record, s2, "2g2f");
        let third = add(&mut record, m1, "4c4d");
        let other = add(&mut record, root, "2g2f");
        Tree {
            record,
            main: [m1, m2, m3],
            side: [s2, s3],
            third,
            other,
        }
    }

    /// ノードごとの、親の番号、手、コメント、しおり、消費時間。[`Record::iter`] の順に並ぶ。
    type Shape = Vec<(Option<usize>, MoveOrSpecialMove, String, String, u64)>;

    fn shape(record: &Record) -> Shape {
        let order: Vec<NodeId> = record.iter().map(|node| node.id()).collect();
        record
            .iter()
            .map(|node| {
                (
                    node.prev()
                        .map(|prev| order.iter().position(|id| *id == prev.id()).unwrap()),
                    node.recorded_move().clone(),
                    node.comment().to_owned(),
                    node.bookmark().to_owned(),
                    node.elapsed_ms().to_bits(),
                )
            })
            .collect()
    }

    fn usis(record: &Record, parent: NodeId) -> Vec<String> {
        std::iter::successors(record.node(parent).unwrap().next(), Node::branch)
            .map(|child| match child.recorded_move() {
                MoveOrSpecialMove::Move(played) => played.usi(),
                MoveOrSpecialMove::Special(_) => "special".to_owned(),
            })
            .collect()
    }

    /// たどれるノードと空でない要素が一致し、全部の子の親、手数、手番が親と合うことを検査する。
    fn assert_links_hold(record: &Record) {
        let reachable = record.iter().count();
        let live = 1 + record.nodes_slots_in_use();
        assert_eq!(reachable, live, "辿れないノードか、空の枠を指す繋ぎがある");
        for node in record.iter() {
            for child in std::iter::successors(node.next(), Node::branch) {
                assert_eq!(child.prev().unwrap().id(), node.id());
                assert_eq!(child.ply(), node.ply() + 1);
            }
        }
    }

    impl Record {
        fn nodes_slots_in_use(&self) -> usize {
            (0..self.nodes.len())
                .filter(|&at| self.nodes.get(at).is_some())
                .count()
        }
    }

    fn cursor_at(record: &Record, node: NodeId) -> RecordCursor {
        let mut cursor = RecordCursor::new(record);
        assert!(cursor.goto_node(record, node));
        cursor
    }

    #[test]
    fn appending_the_next_move_that_is_already_there_only_goes_forward() {
        let t = tree();
        let mut cursor = cursor_at(&t.record, t.main[0]);
        let mut edited = t.record.clone();
        let side_move = usi(&edited, t.main[0], "8c8d");
        edited.append(&mut cursor, side_move, CHECKED).unwrap();

        assert_eq!(shape(&edited), shape(&t.record));
        assert_eq!(cursor.current(), t.side[0]);
        assert!(cursor.is_active_branch(edited.node(t.side[0]).unwrap()));
        assert_eq!(
            cursor.position(),
            &edited.node(t.side[0]).unwrap().position()
        );
    }

    #[test]
    fn appending_a_new_move_adds_the_last_branch_and_leaves_the_previous_version() {
        let t = tree();
        let before = shape(&t.record);
        let mut cursor = cursor_at(&t.record, t.main[0]);
        let mut edited = t.record.clone();
        let new_move = usi(&edited, t.main[0], "9c9d");
        edited.append(&mut cursor, new_move, CHECKED).unwrap();

        assert_eq!(shape(&t.record), before);
        assert_eq!(usis(&edited, t.main[0]), ["3c3d", "8c8d", "4c4d", "9c9d"]);
        let added = edited.node(cursor.current()).unwrap();
        assert_eq!(added.branch_index(), 3);
        assert_eq!(added.ply(), 2);
        assert!(t.record.node(added.id()).is_none());
        assert!(cursor.goto(&edited, 0));
        assert!(cursor.goto(&edited, 2));
        assert_eq!(cursor.current(), added.id());
    }

    #[test]
    fn appending_at_the_end_of_a_line_adds_the_only_next_move() {
        let t = tree();
        let mut cursor = cursor_at(&t.record, t.main[2]);
        let mut edited = t.record.clone();
        let next = usi(&edited, t.main[2], "8c8d");
        edited.append(&mut cursor, next, CHECKED).unwrap();

        assert_eq!(usis(&edited, t.main[2]), ["8c8d"]);
        assert_eq!(cursor.length(&edited), Some(4));
        assert!(cursor.sfen().ends_with(" 5"));
    }

    #[test]
    fn appending_after_a_special_move_goes_back_and_adds_a_sibling() {
        let t = tree();
        let mut edited = t.record.clone();
        let mut cursor = cursor_at(&edited, t.main[0]);
        edited.append(&mut cursor, resign(), CHECKED).unwrap();
        let resigned = cursor.current();
        assert_eq!(
            cursor.position(),
            &edited.node(t.main[0]).unwrap().position()
        );

        let reply = usi(&edited, t.main[0], "1c1d");
        edited.append(&mut cursor, reply, CHECKED).unwrap();
        let reply = edited.node(cursor.current()).unwrap();
        assert_eq!(reply.prev().unwrap().id(), t.main[0]);
        assert_eq!(
            usis(&edited, t.main[0]),
            ["3c3d", "8c8d", "4c4d", "special", "1c1d"]
        );
        assert!(edited.node(resigned).unwrap().next().is_none());
    }

    #[test]
    fn a_move_that_cannot_be_played_changes_neither_the_record_nor_the_cursor() {
        let t = tree();
        let mut edited = t.record.clone();
        let mut cursor = cursor_at(&edited, t.main[0]);
        let before_position = cursor.position().clone();
        // 後手番で、先手の手を指す。
        let wrong_turn = usi(&edited, t.record.first().id(), "2g2f");
        assert_eq!(
            edited.append(&mut cursor, wrong_turn.clone(), CHECKED),
            Err(RecordEditError::InvalidMove)
        );
        assert_eq!(shape(&edited), shape(&t.record));
        assert_eq!(cursor.current(), t.main[0]);
        assert_eq!(cursor.position(), &before_position);
        assert!(edited.append(&mut cursor, wrong_turn, FORCED).is_ok());
    }

    #[test]
    fn a_special_move_with_the_same_name_is_the_same_move() {
        let t = tree();
        let mut edited = t.record.clone();
        let mut cursor = cursor_at(&edited, t.main[2]);
        let sealed = || SpecialMove::from(any_special_move("封じ手"));
        edited.append(&mut cursor, sealed(), CHECKED).unwrap();
        let first = cursor.current();
        edited.append(&mut cursor, sealed(), CHECKED).unwrap();
        assert_eq!(cursor.current(), first);
        edited
            .append(
                &mut cursor,
                SpecialMove::from(any_special_move("中断")),
                CHECKED,
            )
            .unwrap();
        assert_ne!(cursor.current(), first);
        assert_eq!(usis(&edited, t.main[2]), ["special", "special"]);
    }

    #[test]
    fn a_special_move_can_be_appended_at_the_start() {
        let mut record = Record::default();
        let mut cursor = RecordCursor::new(&record);
        record
            .append(
                &mut cursor,
                SpecialMove::from(any_special_move("不戦勝")),
                CHECKED,
            )
            .unwrap();
        assert_eq!(record.node(cursor.current()).unwrap().ply(), 1);
        assert_eq!(cursor.position(), &Position::new());
    }

    #[test]
    fn swapping_with_the_previous_branch_moves_the_node_and_keeps_the_cursor_selection() {
        let t = tree();
        let before = shape(&t.record);
        let mut cursor = cursor_at(&t.record, t.side[1]);
        let mut edited = t.record.clone();
        edited
            .swap_with_previous_branch(t.side[0], &mut cursor)
            .unwrap();

        assert_eq!(shape(&t.record), before);
        assert_eq!(usis(&edited, t.main[0]), ["8c8d", "3c3d", "4c4d"]);
        assert_eq!(edited.node(t.side[0]).unwrap().branch_index(), 0);
        assert!(edited.node(t.side[0]).unwrap().is_first_branch());
        assert_eq!(edited.node(t.main[1]).unwrap().branch_index(), 1);
        assert_eq!(cursor.current(), t.side[1]);
        assert!(cursor.goto(&edited, 0));
        assert!(cursor.goto(&edited, 3));
        assert_eq!(cursor.current(), t.side[1]);
        assert_links_hold(&edited);
    }

    #[test]
    fn swapping_the_last_two_branches_relinks_after_a_middle_sibling() {
        let t = tree();
        let mut edited = t.record.clone();
        let mut cursor = RecordCursor::new(&edited);
        edited
            .swap_with_previous_branch(t.third, &mut cursor)
            .unwrap();
        assert_eq!(usis(&edited, t.main[0]), ["3c3d", "4c4d", "8c8d"]);
        edited.swap_with_next_branch(t.third, &mut cursor).unwrap();
        assert_eq!(shape(&edited), shape(&t.record));
        assert_links_hold(&edited);
    }

    #[test]
    fn swapping_the_first_moves_changes_the_main_line_from_the_start() {
        let t = tree();
        let mut edited = t.record.clone();
        let mut cursor = RecordCursor::new(&edited);
        edited
            .swap_with_previous_branch(t.other, &mut cursor)
            .unwrap();
        let root = edited.first().id();
        assert_eq!(usis(&edited, root), ["2g2f", "7g7f"]);
        assert_eq!(cursor.current(), root);
        cursor.go_forward(&edited);
        assert_eq!(cursor.current(), t.main[0]);
        assert_links_hold(&edited);
    }

    #[test]
    fn repeated_swaps_with_the_previous_branch_make_a_branch_the_main_line() {
        let t = tree();
        let mut edited = t.record.clone();
        let mut cursor = RecordCursor::new(&edited);
        while !edited.node(t.third).unwrap().is_first_branch() {
            edited
                .swap_with_previous_branch(t.third, &mut cursor)
                .unwrap();
        }
        assert_eq!(usis(&edited, t.main[0]), ["4c4d", "3c3d", "8c8d"]);
    }

    #[test]
    fn swapping_without_a_neighbour_is_an_error_and_changes_nothing() {
        let t = tree();
        let mut edited = t.record.clone();
        let mut cursor = RecordCursor::new(&edited);
        let root = edited.first().id();
        assert_eq!(
            edited.swap_with_previous_branch(t.main[0], &mut cursor),
            Err(RecordEditError::NoPreviousBranch)
        );
        assert_eq!(
            edited.swap_with_previous_branch(root, &mut cursor),
            Err(RecordEditError::NoPreviousBranch)
        );
        assert_eq!(
            edited.swap_with_next_branch(t.third, &mut cursor),
            Err(RecordEditError::NoNextBranch)
        );
        assert_eq!(
            edited.swap_with_next_branch(root, &mut cursor),
            Err(RecordEditError::NoNextBranch)
        );
        assert_eq!(shape(&edited), shape(&t.record));
        assert!(cursor.goto(&edited, 3));
        assert_eq!(cursor.current(), t.main[2]);
    }

    #[test]
    fn swapping_keeps_an_implicit_first_branch_selection_on_the_same_node() {
        let t = tree();
        let mut cursor = RecordCursor::new(&t.record);
        let mut edited = t.record.clone();
        edited
            .swap_with_next_branch(t.main[1], &mut cursor)
            .unwrap();
        assert!(cursor.goto(&edited, 3));
        assert_eq!(cursor.current(), t.main[2]);
        assert!(!edited.node(t.main[1]).unwrap().is_first_branch());
    }

    #[test]
    fn removing_the_current_move_goes_back_and_selects_the_first_branch() {
        let t = tree();
        let before = shape(&t.record);
        let mut cursor = cursor_at(&t.record, t.side[0]);
        let mut edited = t.record.clone();
        edited.remove_current_move(&mut cursor).unwrap();

        assert_eq!(shape(&t.record), before);
        assert_eq!(cursor.current(), t.main[0]);
        assert_eq!(
            cursor.position(),
            &edited.node(t.main[0]).unwrap().position()
        );
        assert_eq!(usis(&edited, t.main[0]), ["3c3d", "4c4d"]);
        assert_eq!(edited.node(t.third).unwrap().branch_index(), 1);
        assert!(edited.node(t.side[0]).is_none());
        assert!(edited.node(t.side[1]).is_none());
        assert!(edited.node_mut(t.side[1]).is_none());
        assert!(t.record.node(t.side[1]).is_some());
        assert!(cursor.go_forward(&edited));
        assert_eq!(cursor.current(), t.main[1]);
        assert_links_hold(&edited);
    }

    #[test]
    fn removing_the_first_branch_makes_the_next_branch_the_main_line() {
        let t = tree();
        let mut cursor = cursor_at(&t.record, t.main[1]);
        let mut edited = t.record.clone();
        edited.remove_current_move(&mut cursor).unwrap();
        assert_eq!(usis(&edited, t.main[0]), ["8c8d", "4c4d"]);
        assert!(edited.node(t.main[2]).is_none());
        assert!(cursor.goto(&edited, 3));
        assert_eq!(cursor.current(), t.side[1]);
        assert_links_hold(&edited);
    }

    #[test]
    fn removing_the_current_move_at_the_start_removes_every_move() {
        let t = tree();
        let mut cursor = RecordCursor::new(&t.record);
        let mut edited = t.record.clone();
        edited.remove_current_move(&mut cursor).unwrap();
        assert_eq!(edited.iter().count(), 1);
        assert_eq!(cursor.current(), edited.first().id());
        assert_eq!(
            edited.remove_current_move(&mut cursor),
            Err(RecordEditError::NoNextMove)
        );
        assert_links_hold(&edited);
    }

    #[test]
    fn removing_the_next_moves_keeps_the_node_and_the_cursor() {
        let t = tree();
        let mut cursor = cursor_at(&t.record, t.main[0]);
        let mut edited = t.record.clone();
        edited.remove_next_move(t.main[0]).unwrap();

        assert_eq!(edited.iter().count(), 3);
        assert!(edited.node(t.main[0]).unwrap().next().is_none());
        assert_eq!(
            edited.remove_next_move(t.main[0]),
            Err(RecordEditError::NoNextMove)
        );
        assert_eq!(cursor.current(), t.main[0]);
        assert!(!cursor.go_forward(&edited));
        assert_links_hold(&edited);
    }

    #[test]
    fn a_cursor_inside_the_removed_moves_points_at_no_node_of_the_new_version() {
        let t = tree();
        let mut cursor = cursor_at(&t.record, t.side[1]);
        let mut edited = t.record.clone();
        edited.remove_next_move(t.main[0]).unwrap();
        assert!(!cursor.go_back(&edited));
        assert_eq!(cursor.moves(&edited).map(|moves| moves.len()), None);
        assert_eq!(
            edited.append(&mut cursor, resign(), CHECKED),
            Err(RecordEditError::NodeNotFound)
        );
        assert_eq!(
            edited.remove_current_move(&mut cursor),
            Err(RecordEditError::NodeNotFound)
        );
    }

    #[test]
    fn every_edit_of_a_node_the_version_does_not_have_is_an_error_and_changes_nothing() {
        let t = tree();
        let other = Record::default();
        let foreign = other.first().id();
        let mut edited = t.record.clone();
        let mut cursor = RecordCursor::new(&other);
        let before = shape(&edited);
        let not_found = Err(RecordEditError::NodeNotFound);
        assert_eq!(edited.append(&mut cursor, resign(), CHECKED), not_found);
        assert_eq!(edited.remove_current_move(&mut cursor), not_found);
        assert_eq!(
            edited.swap_with_next_branch(foreign, &mut cursor),
            not_found
        );
        assert_eq!(
            edited.swap_with_previous_branch(foreign, &mut cursor),
            not_found
        );
        assert_eq!(edited.remove_next_move(foreign), not_found);
        assert_eq!(shape(&edited), before);
        assert_eq!(cursor.current(), foreign);
    }

    #[test]
    fn removed_slots_are_emptied_and_their_indices_are_not_reused() {
        let t = tree();
        let mut cursor = cursor_at(&t.record, t.side[0]);
        let mut edited = t.record.clone();
        edited.remove_current_move(&mut cursor).unwrap();
        assert_eq!(edited.nodes_slots_in_use(), 5);
        let readded = usi(&edited, t.main[0], "8c8d");
        edited.append(&mut cursor, readded, CHECKED).unwrap();
        assert_ne!(cursor.current(), t.side[0]);
        assert!(edited.node(t.side[0]).is_none());
        assert_eq!(edited.nodes.len(), 8);
    }

    #[test]
    fn removing_a_main_line_move_removes_its_moves_and_makes_the_next_branch_the_main_line() {
        let t = tree();
        let before = shape(&t.record);
        let mut edited = t.record.clone();
        assert_eq!(edited.count_subtree(t.main[1]), Some(2));
        edited.remove_node(t.main[1]).unwrap();

        assert_eq!(shape(&t.record), before);
        assert_eq!(usis(&edited, t.main[0]), ["8c8d", "4c4d"]);
        assert!(edited.node(t.main[1]).is_none());
        assert!(edited.node(t.main[2]).is_none());
        assert!(edited.node(t.side[1]).is_some());
        assert_eq!(edited.iter().count(), t.record.iter().count() - 2);
        assert_links_hold(&edited);
    }

    #[test]
    fn removing_a_branch_move_removes_its_moves_and_moves_the_later_branches_forward() {
        let t = tree();
        let mut edited = t.record.clone();
        assert_eq!(edited.count_subtree(t.side[0]), Some(2));
        edited.remove_node(t.side[0]).unwrap();

        assert_eq!(usis(&edited, t.main[0]), ["3c3d", "4c4d"]);
        assert_eq!(edited.node(t.third).unwrap().branch_index(), 1);
        assert!(edited.node(t.side[0]).is_none());
        assert!(edited.node(t.side[1]).is_none());
        assert!(edited.node(t.main[2]).is_some());
        assert_links_hold(&edited);
    }

    #[test]
    fn removing_the_last_move_of_a_line_removes_only_that_move() {
        let t = tree();
        let mut edited = t.record.clone();
        assert_eq!(edited.count_subtree(t.main[2]), Some(1));
        edited.remove_node(t.main[2]).unwrap();

        assert!(edited.node(t.main[1]).unwrap().next().is_none());
        assert_eq!(edited.iter().count(), t.record.iter().count() - 1);
        assert_links_hold(&edited);
    }

    #[test]
    fn removing_the_start_node_keeps_it_and_removes_every_move() {
        let t = tree();
        let root = t.record.first().id();
        let mut edited = t.record.clone();
        assert_eq!(edited.count_subtree(root), Some(7));
        edited.remove_node(root).unwrap();

        assert_eq!(edited.iter().count(), 1);
        assert_eq!(edited.first().id(), root);
        assert_eq!(edited.count_subtree(root), Some(0));
        assert_eq!(edited.remove_node(root), Err(RecordEditError::NoNextMove));
        assert_links_hold(&edited);
    }

    #[test]
    fn removing_a_node_the_version_does_not_have_is_an_error_and_changes_nothing() {
        let t = tree();
        let foreign = Record::default().first().id();
        let mut edited = t.record.clone();
        edited.remove_node(t.side[0]).unwrap();
        let before = shape(&edited);
        assert_eq!(
            edited.remove_node(foreign),
            Err(RecordEditError::NodeNotFound)
        );
        assert_eq!(
            edited.remove_node(t.side[1]),
            Err(RecordEditError::NodeNotFound)
        );
        assert_eq!(edited.count_subtree(foreign), None);
        assert_eq!(edited.count_subtree(t.side[0]), None);
        assert_eq!(shape(&edited), before);
    }

    #[test]
    fn a_cursor_that_selected_the_removed_branch_goes_forward_along_the_first_branch() {
        let t = tree();
        let mut cursor = cursor_at(&t.record, t.side[0]);
        assert!(cursor.go_back(&t.record));
        let mut edited = t.record.clone();
        edited.remove_node(t.side[0]).unwrap();
        assert_eq!(cursor.current(), t.main[0]);
        assert!(cursor.go_forward(&edited));
        assert_eq!(cursor.current(), t.main[1]);
    }

    #[test]
    fn removing_any_node_leaves_the_other_nodes_in_the_same_order() {
        let t = tree();
        for node in t.record.iter() {
            let id = node.id();
            let kept: Vec<NodeId> = t
                .record
                .iter()
                .filter(|kept| {
                    kept.prev().is_none()
                        || !std::iter::successors(Some(*kept), Node::prev).any(|at| at.id() == id)
                })
                .map(|kept| kept.id())
                .collect();
            let mut edited = t.record.clone();
            edited.remove_node(id).unwrap();
            let left: Vec<NodeId> = edited.iter().map(|left| left.id()).collect();
            assert_eq!(left, kept, "ノード {}", node.ply());
            assert_eq!(
                t.record.count_subtree(id),
                Some(t.record.iter().count() - kept.len()),
                "ノード {}",
                node.ply()
            );
            assert_links_hold(&edited);
        }
    }

    #[test]
    fn writing_comments_times_bookmarks_and_metadata_leaves_the_previous_version() {
        let t = tree();
        let before = shape(&t.record);
        let mut edited = t.record.clone();
        let mut node = edited.node_mut(t.main[1]).unwrap();
        node.set_comment("好手");
        node.set_elapsed_ms(3000.0);
        node.set_bookmark("中盤");
        let mut metadata = RecordMetadata::new();
        metadata.set_custom_metadata("棋戦", "研究会");
        edited.set_metadata(metadata.clone());

        assert_eq!(shape(&t.record), before);
        assert_eq!(t.record.metadata(), &RecordMetadata::new());
        let written = edited.node(t.main[1]).unwrap();
        assert_eq!(
            (written.comment(), written.elapsed_ms(), written.bookmark()),
            ("好手", 3000.0, "中盤")
        );
        assert_eq!(edited.metadata(), &metadata);
        assert_eq!(edited.node(t.main[2]).unwrap().total_elapsed_ms(), 0.0);
        assert_eq!(edited.node(t.side[1]).unwrap().comment(), "");
    }

    mod properties {
        use super::*;
        use proptest::prelude::*;
        use proptest::test_runner::RngSeed;

        /// `tests/support/config.rs` の設定に合わせる。
        fn config(cases: u32) -> ProptestConfig {
            let from_env = ProptestConfig::default();
            ProptestConfig {
                cases: if std::env::var_os("PROPTEST_CASES").is_some() {
                    from_env.cases
                } else {
                    cases
                },
                rng_seed: if std::env::var_os("PROPTEST_RNG_SEED").is_some() {
                    from_env.rng_seed
                } else {
                    RngSeed::Fixed(0x6f78_7368_6f67_6936)
                },
                failure_persistence: None,
                ..from_env
            }
        }

        /// 乱数で選ぶ編集。番号は、実行するときの候補の数で割った余りにする。
        #[derive(Debug, Clone)]
        enum Edit {
            /// 合法手の番号。真なら、既にある次の手から選ぶ。
            Append(usize, bool),
            AppendResign,
            RemoveCurrent,
            RemoveNext,
            SwapNext,
            SwapPrevious,
            /// [`Record::iter`] の順のノードの番号。
            RemoveNextAt(usize),
            SwapNextAt(usize),
            SwapPreviousAt(usize),
            Back,
            Forward,
            Switch(usize),
            /// [`Record::iter`] の順のノードの番号。
            GotoNode(usize),
            /// 棋譜を複製して残し、後の編集で変わらないことを検査する。
            Keep,
        }

        fn edit() -> impl Strategy<Value = Edit> {
            prop_oneof![
                8 => (any::<usize>(), any::<bool>()).prop_map(|(at, existing)| Edit::Append(at, existing)),
                1 => Just(Edit::AppendResign),
                2 => Just(Edit::RemoveCurrent),
                1 => Just(Edit::RemoveNext),
                2 => Just(Edit::SwapNext),
                2 => Just(Edit::SwapPrevious),
                1 => any::<usize>().prop_map(Edit::RemoveNextAt),
                2 => any::<usize>().prop_map(Edit::SwapNextAt),
                2 => any::<usize>().prop_map(Edit::SwapPreviousAt),
                3 => Just(Edit::Back),
                2 => Just(Edit::Forward),
                2 => any::<usize>().prop_map(Edit::Switch),
                2 => any::<usize>().prop_map(Edit::GotoNode),
                1 => Just(Edit::Keep),
            ]
        }

        fn apply(record: &mut Record, cursor: &mut RecordCursor, edit: &Edit) {
            let current = cursor.current();
            let node_at = |record: &Record, at: usize| {
                let nodes: Vec<NodeId> = record.iter().map(|node| node.id()).collect();
                nodes[at % nodes.len()]
            };
            match *edit {
                Edit::Append(at, existing) => {
                    let children: Vec<MoveOrSpecialMove> =
                        std::iter::successors(record.node(current).unwrap().next(), Node::branch)
                            .map(|child| child.recorded_move().clone())
                            .collect();
                    let chosen = if existing && !children.is_empty() {
                        children[at % children.len()].clone()
                    } else {
                        let legal = cursor.position().list_legal_moves();
                        if legal.is_empty() {
                            return;
                        }
                        legal[at % legal.len()].into()
                    };
                    let _ = record.append(cursor, chosen, CHECKED);
                }
                Edit::AppendResign => record.append(cursor, resign(), CHECKED).unwrap(),
                Edit::RemoveCurrent => {
                    let _ = record.remove_current_move(cursor);
                }
                Edit::RemoveNext => {
                    let _ = record.remove_next_move(current);
                }
                Edit::SwapNext => {
                    let _ = record.swap_with_next_branch(current, cursor);
                }
                Edit::SwapPrevious => {
                    let _ = record.swap_with_previous_branch(current, cursor);
                }
                Edit::RemoveNextAt(at) => {
                    let _ = record.remove_next_move(node_at(record, at));
                    if record.node(cursor.current()).is_none() {
                        *cursor = RecordCursor::new(record);
                    }
                }
                Edit::SwapNextAt(at) => {
                    let _ = record.swap_with_next_branch(node_at(record, at), cursor);
                }
                Edit::SwapPreviousAt(at) => {
                    let _ = record.swap_with_previous_branch(node_at(record, at), cursor);
                }
                Edit::Back => {
                    cursor.go_back(record);
                }
                Edit::Forward => {
                    cursor.go_forward(record);
                }
                Edit::Switch(index) => {
                    cursor.switch_branch_by_index(record, index % 4);
                }
                Edit::GotoNode(at) => {
                    cursor.goto_node(record, node_at(record, at));
                }
                Edit::Keep => {}
            }
        }

        proptest! {
            #![proptest_config(config(64))]

            #[test]
            fn random_edits_keep_the_links_the_cursor_and_the_kept_versions(
                edits in proptest::collection::vec(edit(), 0..200),
            ) {
                let mut record = Record::default();
                let mut cursor = RecordCursor::new(&record);
                let mut kept: Vec<(Record, Shape)> = Vec::new();
                for edit in &edits {
                    if matches!(edit, Edit::Keep) {
                        kept.push((record.clone(), shape(&record)));
                    }
                    apply(&mut record, &mut cursor, edit);
                    assert_links_hold(&record);
                    let current = record.node(cursor.current()).unwrap();
                    prop_assert_eq!(cursor.position(), &current.position());
                    prop_assert!(cursor.moves_before(&record).unwrap().iter().all(|node| cursor.is_active_branch(*node)));
                }
                for (version, before) in &kept {
                    prop_assert_eq!(&shape(version), before);
                }
            }
        }
    }
}
