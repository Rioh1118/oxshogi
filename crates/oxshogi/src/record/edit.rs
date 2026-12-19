//! 棋譜の編集。手を足す・分岐を並べ替える・手を消す。
//!
//! 形の理由は `docs/decisions.md` の「棋譜の編集を置いたこと」にある。

use super::{Node, NodeId, Record, RecordCursor};
use crate::moves::MoveOrSpecialMove;
use crate::position::DoMoveOption;
use std::error::Error;
use std::fmt;

/// 棋譜を編集できなかった理由。編集の関数がこれを返すときは、版もカーソルも変えない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RecordEditError {
    /// 版が、渡したノード（カーソルを受ける関数では今のノード）を持たない。別の棋譜のノードか、消したノード。
    NodeNotFound,
    /// 指し手を、カーソルの今の局面で指せない。
    InvalidMove,
    /// 前の兄弟（前の分岐）が無い。最初の分岐か、開始局面のノード。
    NoPreviousBranch,
    /// 次の兄弟（次の分岐）が無い。
    NoNextBranch,
    /// 次の手が無い。
    NoNextMove,
    /// ノードの数が、[`NodeId`] の添字で数えられる上限（`u32::MAX`）に達した。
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

/// 編集の関数は、`&mut self` のこの値だけを書き換える。前の版を残すなら、先に複製（`clone`。手の数によらず安い）する。
// 書き換えは複製（`edited`）に当て、全部が済んでから `self` と入れ替える。途中で失敗しても、版もカーソルも変えない。
// 1つのノードを足すだけの `append` は複製しない。複製すると、足す所の葉と親のノードを毎回写すことになる。足す関数は
// 失敗するときに何も変えない。
impl Record {
    /// カーソルの今の手の次に手 `recorded_move` を足し、カーソルを足した手へ進める。
    ///
    /// 同じ手が次の手にあれば、足さずにその手へ進む。無ければ最後の分岐として足す。進んだ手を、その分岐点で選ぶ。
    /// 今の手が特殊な指し手（投了など）なら、その前のノードへ戻ってから足す。指し手はカーソルの今の局面で `option` に
    /// 従って指す。
    ///
    /// # Errors
    ///
    /// 版もカーソルも変えずに、次を返す。
    ///
    /// - 版がカーソルの今のノードを持たない: [`RecordEditError::NodeNotFound`]
    /// - 指し手を今の局面で指せない: [`RecordEditError::InvalidMove`]
    /// - ノードを足す添字が無い: [`RecordEditError::TooManyNodes`]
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
        // カーソルの局面で指せるかを見て、王手と次の手番もその局面から決める。確認せずに指した手のある棋譜では、
        // ルートから指し直した局面（`append_after` が使う）と違うことがある。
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

    /// ノード `node` を、次の兄弟（次の分岐）と並べ替える。
    ///
    /// カーソル `cursor` は動かさず、その分岐点で選んでいたノードを、並べ替えた後も選ぶ。カーソルは、選択を保ちたいものを
    /// 渡す。今の手を並べ替えるなら、`node` にカーソルの今の手を渡す。
    ///
    /// # Errors
    ///
    /// 版もカーソルも変えずに、版が `node` を持たなければ [`RecordEditError::NodeNotFound`]、次の兄弟が無ければ
    /// [`RecordEditError::NoNextBranch`] を返す。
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

    /// ノード `node` を、前の兄弟（前の分岐）と並べ替える。分岐を本譜にするには、[`Node::is_first_branch`] が真になるまで
    /// 繰り返す。
    ///
    /// カーソル `cursor` は動かさず、その分岐点で選んでいたノードを、並べ替えた後も選ぶ。カーソルは、選択を保ちたいものを
    /// 渡す。今の手を並べ替えるなら、`node` にカーソルの今の手を渡す。
    ///
    /// # Errors
    ///
    /// 版もカーソルも変えずに、版が `node` を持たなければ [`RecordEditError::NodeNotFound`]、`node` が最初の分岐か
    /// 開始局面のノードなら [`RecordEditError::NoPreviousBranch`] を返す。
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
        // `pair` を指していた繋ぎ。`pair` が最初の分岐なら親の `next`、そうでなければその前の兄弟の `branch`。
        let link_owner = at.checked_sub(2).and_then(|k| siblings.get(k)).copied();

        let mut edited = self.clone();
        edited
            .move_before(target.index, pair, link_owner.unwrap_or(parent.index))
            .ok_or(RecordEditError::NodeNotFound)?;
        cursor.keep_selection(parent);
        *self = edited;
        Ok(())
    }

    // 兄弟 `target` を、その前の兄弟 `pair` の前へ動かす。`link_owner` は `pair` を指していたノード（親か、前の兄弟）。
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

    /// カーソルの今の手と、その後ろの手を全部消し、カーソルを1手前へ戻す。
    ///
    /// 戻った分岐点では最初の分岐を選び直す。カーソルが開始局面にいれば、次の手を全部消し
    /// （[`Record::remove_next_move`]）、カーソルは動かない。消したノードの [`NodeId`] は、この版では何も指さない。
    /// 版の変わり方は、今のノードを渡した [`Record::remove_node`] と同じ。
    ///
    /// # Errors
    ///
    /// 版もカーソルも変えずに、版がカーソルの今のノードを持たなければ [`RecordEditError::NodeNotFound`]、開始局面に
    /// いて次の手が無ければ [`RecordEditError::NoNextMove`] を返す。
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
            // 消した後の版には今のノードが無いので、消す前の版で戻る。戻った分岐点の選択は、消したノードを指したまま
            // 残る。版に無いノードの選択は最初の子を選ぶ。
            cursor.go_back(&before);
        }
        Ok(())
    }

    /// ノード `node` とその後ろの手を、全部消す。カーソルは受けず、変えない。
    ///
    /// `node` は兄弟の並びから外れ、後ろの兄弟が1つずつ前へ詰まる。本譜の手を消すと、次の分岐が本譜になる。
    /// `node` が開始局面のノードなら、開始局面は残して次の手を全部消す（[`Record::remove_next_move`]）。消したノードの
    /// [`NodeId`] は、この版では何も指さない。消える手の数は [`Record::count_subtree`]。
    ///
    /// カーソルの今の手が消した手の中にあれば、カーソルはこの版に無いノードを指す（[`Record::remove_next_move`] と同じ）。
    /// カーソルの分岐の選択が消したノードを指していれば、その分岐点では最初の分岐を選ぶ。
    ///
    /// # Errors
    ///
    /// 版を変えずに、版が `node` を持たなければ [`RecordEditError::NodeNotFound`]、`node` が開始局面のノードで次の手が
    /// 無ければ [`RecordEditError::NoNextMove`] を返す。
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

    /// [`Record::remove_node`] にノード `node` を渡したときに消える手の数。`node` とその後ろの全部の手を数える。
    /// 開始局面のノードは手でなく消えないので数えない。版が `node` を持たなければ `None`。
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

    /// ノード `node` の次の手を、分岐も含めて全部消す。
    ///
    /// カーソルは変えない。カーソルの今の手が消した手の中にあれば、カーソルはこの版に無いノードを指し、今の手の操作は
    /// 全部 `false` を返す。そのときは [`RecordCursor::new`] で作り直す（分岐の選択は最初の分岐に戻る）。消す前に、
    /// カーソルを `node` へ動かしておけば作り直さずに済む。
    ///
    /// # Errors
    ///
    /// 版を変えずに、版が `node` を持たなければ [`RecordEditError::NodeNotFound`]、次の手が無ければ
    /// [`RecordEditError::NoNextMove`] を返す。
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

    // ノード `index` を兄弟の並びから外し、その部分木の枠を空にする。開始局面のノードは外せない。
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

    // ノード `root` とその子孫の枠を空にする。`root` の兄弟は残す。消した枠は詰めず、添字を使い回さない。
    fn clear_subtree(&mut self, root: u32) {
        let mut removed = Vec::new();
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

    /// 木の形を、forEach の順のノードごとに (親の添字, 手, コメント, しおり, 消費時間) で書く。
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

    /// 繋ぎが崩れていない: 辿れるノードと、空でない枠が同じで、子の親・手数・手番が親と合う。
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
        // 足した手を選んだので、開始局面へ戻ってから進むと足した手に着く。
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
        // 後手の番に、先手の手を指す。
        let wrong_turn = usi(&edited, t.record.first().id(), "2g2f");
        assert_eq!(
            edited.append(&mut cursor, wrong_turn.clone(), CHECKED),
            Err(RecordEditError::InvalidMove)
        );
        assert_eq!(shape(&edited), shape(&t.record));
        assert_eq!(cursor.current(), t.main[0]);
        assert_eq!(cursor.position(), &before_position);
        // 確認しなければ足せる。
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

        /// `tests/support/config.rs` と同じ決まり: 種と件数を固定し、反例をファイルに残さない。環境変数で渡せば、それを使う。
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

        /// 添字の引数は、その時の候補の数で割った余りにする。
        #[derive(Debug, Clone)]
        enum Edit {
            /// 合法手の一覧の添字。次の手があれば、半分はその中から選ぶ。
            Append(usize, bool),
            AppendResign,
            RemoveCurrent,
            RemoveNext,
            SwapNext,
            SwapPrevious,
            /// 今の手でないノード（forEach の順の添字）の後続を消す・並べ替える。obs-shogi が分岐の一覧から選んで編集する形。
            RemoveNextAt(usize),
            SwapNextAt(usize),
            SwapPreviousAt(usize),
            Back,
            Forward,
            Switch(usize),
            /// forEach の順の添字。
            GotoNode(usize),
            /// 今の版を取っておき、後で変わっていないかを見る。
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
                    // 次の手は特殊な指し手の後にもあるので、指せないこともある。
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
                    // 今の手が消した手の中にあれば、`remove_next_move` の説明どおり作り直す。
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

            // 要件 6・7: 乱数の編集の列を流しても、繋ぎが崩れず、カーソルは版にあるノードにいて、その局面はルートから
            // 指し直した局面と同じ（確認して指した手だけなので）。途中で取っておいた版は、後の編集で変わらない。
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
