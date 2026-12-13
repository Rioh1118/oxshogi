//! 棋譜の今の手（[`RecordCursor`]）。版の外に持ち、操作は版を引数に受ける。
//!
//! 形の理由は `docs/decisions.md` の「今の手の型の形を決めたこと」にある。

mod game_outcome;
mod repetition;

pub use game_outcome::{GameOutcome, GameRules};

use super::{Node, NodeId, Record};
use crate::moves::MoveOrSpecialMove;
use crate::position::{DoMoveOption, Position};
use repetition::PlayedLine;
use std::collections::HashMap;

/// 棋譜の今の手。今のノードと、その局面と、分岐点ごとに選んでいる分岐を持つ（tsshogi の `Record` の今の手）。
///
/// 版（[`Record`]）の外の値で、版を変えない。操作と問い合わせは版を引数に受ける。[`NodeId`] は同じノードなら
/// どの版でも同じなので、編集した新しい版にもそのまま渡せる。渡した版が今のノードを持たないとき（別の棋譜、
/// 今のノードを消した版）は、動かす操作は何も変えずに `false` を、版の要る問い合わせは `None` を返す。
///
/// 局面は tsshogi と同じく、進むと手を確認せずに指し、戻ると [`Position::undo_move`] で戻す。確認せずに指した手の
/// ある棋譜では、[`Node::position`]（開始局面から指し直す）と違うことがある。
#[derive(Debug, Clone)]
pub struct RecordCursor {
    current: NodeId,
    ply: usize,
    position: Position,
    // 分岐点（親のノード）ごとに選んだ子。無い親は最初の子を選ぶ。tsshogi が `activeBranch` の印を書く所でだけ書く。
    selected_children: HashMap<NodeId, NodeId>,
    // 千日手の回数。局面を動かす所（`go_back`・`enter`・`switch_branch_by_index`）でだけ動かす。
    line: PlayedLine,
}

// 記録された手は、確認せずに指す（tsshogi の `goForward` と同じ）。
const REPLAY: DoMoveOption = DoMoveOption {
    ignore_validation: true,
};

impl RecordCursor {
    /// 棋譜 `record` の開始局面にいて、全部の分岐点で最初の分岐を選んだカーソルを作る。
    ///
    /// tsshogi の読み手が読み終えた後（`goto(0)` と `resetAllBranchSelection`）と同じ状態。ただし局面は開始局面そのもので、
    /// 確認で弾かれる手を戻したずれを持たない（DIFF-023）。
    pub fn new(record: &Record) -> Self {
        let position = Position::clone(&record.initial_position);
        Self {
            current: record.first().id(),
            ply: 0,
            line: PlayedLine::new(record.first(), &position),
            position,
            selected_children: HashMap::new(),
        }
    }

    /// 今のノード。ノードは [`Record::node`] で引く。
    pub fn current(&self) -> NodeId {
        self.current
    }

    /// 今の局面。
    pub fn position(&self) -> &Position {
        &self.position
    }

    /// 今の局面の SFEN。手数の欄は今の手数に 1 を足した数（次に指す手の手数）。
    pub fn sfen(&self) -> String {
        let next_ply = i32::try_from(self.ply.saturating_add(1)).unwrap_or(i32::MAX);
        self.position.sfen_with_next_ply(next_ply)
    }

    /// 開始局面から今のノードを通り、選んでいる分岐を末端まで辿ったノードの並び。開始局面のノードを含む。
    ///
    /// `record` が今のノードを持たなければ `None`。
    pub fn moves<'r>(&self, record: &'r Record) -> Option<Vec<Node<'r>>> {
        let mut moves = self.moves_before(record)?;
        let mut node = moves.last().copied();
        while let Some(next) = node.and_then(|node| self.selected_child(node)) {
            moves.push(next);
            node = Some(next);
        }
        Some(moves)
    }

    /// 開始局面から今のノードまでのノードの並び。開始局面のノードと今のノードを含む。
    ///
    /// `record` が今のノードを持たなければ `None`。
    pub fn moves_before<'r>(&self, record: &'r Record) -> Option<Vec<Node<'r>>> {
        let mut route = vec![record.node(self.current)?];
        while let Some(prev) = route.last().and_then(Node::prev) {
            route.push(prev);
        }
        route.reverse();
        Some(route)
    }

    /// 今のノードから選んでいる分岐を末端まで辿った、末端のノードの手数。要素の数ではない。
    ///
    /// `record` が今のノードを持たなければ `None`。
    pub fn length(&self, record: &Record) -> Option<usize> {
        let mut node = record.node(self.current)?;
        while let Some(next) = self.selected_child(node) {
            node = next;
        }
        Some(node.ply())
    }

    /// 今のノードの兄弟の最初（最初の分岐）。開始局面にいれば開始局面のノード。
    ///
    /// `record` が今のノードを持たなければ `None`。
    pub fn branch_begin<'r>(&self, record: &'r Record) -> Option<Node<'r>> {
        let current = record.node(self.current)?;
        Some(
            current
                .prev()
                .and_then(|parent| parent.next())
                .unwrap_or(current),
        )
    }

    /// ノード `node` が、その分岐点で選んでいる分岐なら真。開始局面のノードは真。
    pub fn is_active_branch(&self, node: Node<'_>) -> bool {
        match node.prev() {
            None => true,
            Some(parent) => self
                .selected_child(parent)
                .is_some_and(|selected| selected.index == node.index),
        }
    }

    /// 1手前（親のノード）へ戻る。今の手の指し手は局面から戻す。
    ///
    /// 開始局面にいるときと、`record` が今のノードを持たないときは、動かずに `false`。
    pub fn go_back(&mut self, record: &Record) -> bool {
        let Some(current) = record.node(self.current) else {
            return false;
        };
        let Some(prev) = current.prev() else {
            return false;
        };
        self.line.leave(&self.position);
        if let MoveOrSpecialMove::Move(played) = current.recorded_move() {
            self.position.undo_move(*played);
        }
        self.current = prev.id();
        self.ply = prev.ply();
        true
    }

    /// 1手先（選んでいる分岐の子）へ進む。その手を確認せずに指す。
    ///
    /// 次の手が無いときと、`record` が今のノードを持たないときは、動かずに `false`。
    pub fn go_forward(&mut self, record: &Record) -> bool {
        let Some(next) = record
            .node(self.current)
            .and_then(|current| self.selected_child(current))
        else {
            return false;
        };
        self.enter(next);
        true
    }

    /// 選んでいる分岐を辿って、手数 `ply` のノードへ動く。
    ///
    /// 着けば `true`。その手数が今の手順の末端より先にあるときは、末端まで進んで `false`。`record` が今のノードを
    /// 持たないときは、動かずに `false`。tsshogi の `goto` は戻り値を持たない。
    pub fn goto(&mut self, record: &Record, ply: usize) -> bool {
        while ply < self.ply {
            if !self.go_back(record) {
                return false;
            }
        }
        while ply > self.ply {
            if !self.go_forward(record) {
                return false;
            }
        }
        record.node(self.current).is_some()
    }

    /// ノード `node` へ動き、開始局面からそこまでの分岐点で、その経路の分岐を選ぶ。
    ///
    /// tsshogi と同じく、開始局面まで1手ずつ戻ってから、1手ずつ進んで分岐を選ぶ。`node` か今のノードを `record` が
    /// 持たないときは、動かずに `false`。
    pub fn goto_node(&mut self, record: &Record, node: NodeId) -> bool {
        let (Some(target), Some(_)) = (record.node(node), record.node(self.current)) else {
            return false;
        };
        let mut route = vec![target];
        while let Some(prev) = route.last().and_then(Node::prev) {
            route.push(prev);
        }
        self.goto(record, 0);
        // 末尾が開始局面のノードで、そこから先を浅い順に辿る。
        for step in route.iter().rev().skip(1) {
            self.go_forward(record);
            self.switch_branch_by_index(record, step.branch_index());
        }
        true
    }

    /// 全部の分岐点で最初の分岐を選び直す。今の手順の上に最初でない分岐があれば、一番浅いものの親まで戻る。
    ///
    /// `record` が今のノードを持たないときは、何も変えずに `false`。tsshogi の `resetAllBranchSelection` は
    /// 戻り値を持たない。
    pub fn reset_all_branch_selection(&mut self, record: &Record) -> bool {
        let Some(current) = record.node(self.current) else {
            return false;
        };
        let mut confluence = current.id();
        let mut node = current;
        while let Some(prev) = node.prev() {
            if !node.is_first_branch() {
                confluence = prev.id();
            }
            node = prev;
        }
        self.selected_children.clear();
        while self.current != confluence {
            if !self.go_back(record) {
                break;
            }
        }
        true
    }

    /// 今のノードの兄弟のうち、番号 `index`（最初の分岐が 0。tsshogi の `branchIndex`）の分岐へ移り、それを選ぶ。
    ///
    /// 今のノードがその番号なら、何もせずに `true`。その番号の兄弟が無いときと、開始局面にいるときは、動かずに
    /// `false`。`record` が今のノードを持たないときも `false`。
    pub fn switch_branch_by_index(&mut self, record: &Record, index: usize) -> bool {
        let Some(current) = record.node(self.current) else {
            return false;
        };
        if current.branch_index() == index {
            return true;
        }
        let Some(parent) = current.prev() else {
            return false;
        };
        let target = std::iter::successors(parent.next(), Node::branch).nth(index);
        let Some(target) = target else {
            // tsshogi は兄弟の印を全部消してから今のノードに付け直す。選んでいるのは今のノードのまま。
            self.selected_children.insert(parent.id(), current.id());
            return false;
        };
        self.line.leave(&self.position);
        if let MoveOrSpecialMove::Move(played) = current.recorded_move() {
            self.position.undo_move(*played);
        }
        self.selected_children.insert(parent.id(), target.id());
        self.current = target.id();
        self.ply = target.ply();
        if let MoveOrSpecialMove::Move(played) = target.recorded_move() {
            self.position.do_move(*played, REPLAY);
        }
        self.line.enter(target, &self.position);
        true
    }

    /// しおり `bookmark` のあるノードへ動き、そこまでの分岐点で、その経路の分岐を選ぶ。
    ///
    /// 今のノードのしおりが `bookmark` なら、何もせずに `true`（空の文字列も、しおりの無いノードで `true`）。
    /// 同じしおりが2つ以上あれば、[`Record::iter`] の順で最初のノードへ動く。tsshogi と同じく、今の手順と合流する
    /// ノードまで戻ってから進む。進む手は確認せずに指す（DIFF-022: tsshogi は確認して指し、確認で弾かれる手の先の
    /// しおりで止まらなくなる）。そのしおりが無いときと、`record` が今のノードを持たないときは、動かずに `false`。
    pub fn jump_to_bookmark(&mut self, record: &Record, bookmark: &str) -> bool {
        let Some(current) = record.node(self.current) else {
            return false;
        };
        if current.bookmark() == bookmark {
            return true;
        }
        let Some(target) = record.iter().find(|node| node.bookmark() == bookmark) else {
            return false;
        };
        // 添字が手数になる、開始局面からしおりのノードまでの経路。
        let mut route = vec![target];
        while let Some(prev) = route.last().and_then(Node::prev) {
            route.push(prev);
        }
        route.reverse();
        while route.get(self.ply).map(Node::id) != Some(self.current) {
            if !self.go_back(record) {
                break;
            }
        }
        for &step in route.iter().skip(self.ply + 1) {
            if let Some(parent) = step.prev() {
                self.selected_children.insert(parent.id(), step.id());
            }
            self.enter(step);
        }
        true
    }

    /// 今のノードの次に足した手 `appended` へ進み、それを選ぶ。tsshogi の `Record.append` が木に手を足した後の、
    /// 今の手の動き。今のノードが特殊な指し手なら、その前のノードへ戻ってから進む（[`Record::append_after`] は
    /// 特殊な指し手の後に続けず、その前のノードの次に足す）。`appended` が今のノードの子でなく、
    /// 今のノードが特殊な指し手のときのその前のノードの子でもなければ、動かずに `false`。
    pub(crate) fn enter_appended(&mut self, record: &Record, appended: NodeId) -> bool {
        let (Some(child), Some(current)) = (record.node(appended), record.node(self.current))
        else {
            return false;
        };
        let Some(parent) = child.prev() else {
            return false;
        };
        if parent.index != current.index {
            let behind_special = matches!(current.recorded_move(), MoveOrSpecialMove::Special(_))
                && current
                    .prev()
                    .is_some_and(|prev| prev.index == parent.index);
            if !behind_special || !self.go_back(record) {
                return false;
            }
        }
        self.selected_children.insert(parent.id(), child.id());
        self.enter(child);
        true
    }

    /// 分岐点 `parent` で今選んでいる子を、表に書き留める。表に無い分岐点は最初の子を選ぶので、兄弟を並べ替える前に
    /// 書き留めないと、最初になった別の子へ選択が移る。tsshogi の `activeBranch` の印はノードに付き、並べ替えで動かない。
    pub(crate) fn keep_selection(&mut self, parent: Node<'_>) {
        if let Some(selected) = self.selected_child(parent) {
            self.selected_children.insert(parent.id(), selected.id());
        }
    }

    /// `parent` の子のうち、選んでいる子。子が無ければ `None`。選んだ子がこの版で `parent` の子でなければ、最初の子。
    fn selected_child<'r>(&self, parent: Node<'r>) -> Option<Node<'r>> {
        let first = parent.next()?;
        let selected = self
            .selected_children
            .get(&parent.id())
            .and_then(|id| parent.record.node(*id))
            .filter(|child| child.data.prev == Some(parent.index));
        Some(selected.unwrap_or(first))
    }

    /// 今のノードの子 `child` へ進み、その手を確認せずに指す。選択は変えない。
    fn enter(&mut self, child: Node<'_>) {
        if let MoveOrSpecialMove::Move(played) = child.recorded_move() {
            self.position.do_move(*played, REPLAY);
        }
        self.line.enter(child, &self.position);
        self.current = child.id();
        self.ply = child.ply();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moves::{special_move, SpecialMove, SpecialMoveType};

    const FORCED: DoMoveOption = DoMoveOption {
        ignore_validation: true,
    };

    fn usi(record: &Record, at: NodeId, text: &str) -> MoveOrSpecialMove {
        let position = record.node(at).unwrap().position();
        position.create_move_by_usi(text).unwrap().into()
    }

    fn append(record: &mut Record, at: NodeId, text: &str) -> NodeId {
        let played = usi(record, at, text);
        record.append_after(at, played, FORCED).unwrap()
    }

    /// 開始局面 ─ 7g7f ─ 3c3d ─ 2g2f
    ///          │      └ 8c8d ─ 2g2f（しおり「深い」）
    ///          └ 2g2f ─ 8c8d
    struct Tree {
        record: Record,
        main: [NodeId; 3],
        side: [NodeId; 2],
        other: [NodeId; 2],
    }

    fn tree() -> Tree {
        let mut record = Record::default();
        let root = record.first().id();
        let m1 = append(&mut record, root, "7g7f");
        let m2 = append(&mut record, m1, "3c3d");
        let m3 = append(&mut record, m2, "2g2f");
        let s2 = append(&mut record, m1, "8c8d");
        let s3 = append(&mut record, s2, "2g2f");
        record.node_mut(s3).unwrap().set_bookmark("深い");
        let o1 = append(&mut record, root, "2g2f");
        let o2 = append(&mut record, o1, "8c8d");
        Tree {
            record,
            main: [m1, m2, m3],
            side: [s2, s3],
            other: [o1, o2],
        }
    }

    #[test]
    fn a_new_cursor_is_at_the_start_and_follows_the_first_branches() {
        let t = tree();
        let cursor = RecordCursor::new(&t.record);
        assert_eq!(cursor.current(), t.record.first().id());
        assert_eq!(cursor.length(&t.record), Some(3));
        let line: Vec<NodeId> = cursor
            .moves(&t.record)
            .unwrap()
            .iter()
            .map(Node::id)
            .collect();
        assert_eq!(
            line,
            [t.record.first().id(), t.main[0], t.main[1], t.main[2]]
        );
    }

    #[test]
    fn the_cursor_remembers_a_selection_off_the_current_line() {
        let t = tree();
        let mut cursor = RecordCursor::new(&t.record);
        assert!(cursor.goto_node(&t.record, t.side[1]));
        // 開始局面の別の分岐へ移ってから戻っても、1手目の先の選択は残る。
        assert!(cursor.goto(&t.record, 0));
        assert!(cursor.go_forward(&t.record));
        assert!(cursor.switch_branch_by_index(&t.record, 1));
        assert_eq!(cursor.current(), t.other[0]);
        assert!(cursor.switch_branch_by_index(&t.record, 0));
        assert!(cursor.goto(&t.record, 3));
        assert_eq!(cursor.current(), t.side[1]);
    }

    #[test]
    fn going_past_the_end_stops_at_the_end_and_returns_false() {
        let t = tree();
        let mut cursor = RecordCursor::new(&t.record);
        assert!(!cursor.goto(&t.record, 100));
        assert_eq!(cursor.current(), t.main[2]);
        assert!(!cursor.go_forward(&t.record));
        assert!(cursor.goto(&t.record, 0));
        assert!(!cursor.go_back(&t.record));
    }

    #[test]
    fn a_missing_branch_returns_false_and_does_not_move() {
        let t = tree();
        let mut cursor = RecordCursor::new(&t.record);
        assert!(!cursor.switch_branch_by_index(&t.record, 1));
        assert!(cursor.switch_branch_by_index(&t.record, 0));
        cursor.go_forward(&t.record);
        let before = cursor.position().clone();
        assert!(!cursor.switch_branch_by_index(&t.record, 2));
        assert!(!cursor.switch_branch_by_index(&t.record, usize::MAX));
        assert_eq!(cursor.current(), t.main[0]);
        assert_eq!(cursor.position(), &before);
    }

    #[test]
    fn a_missing_bookmark_returns_false_and_does_not_move() {
        let t = tree();
        let mut cursor = RecordCursor::new(&t.record);
        cursor.go_forward(&t.record);
        assert!(!cursor.jump_to_bookmark(&t.record, "無いしおり"));
        assert_eq!(cursor.current(), t.main[0]);
        assert!(cursor.jump_to_bookmark(&t.record, "深い"));
        assert_eq!(cursor.current(), t.side[1]);
        assert_eq!(
            cursor.position(),
            &t.record.node(t.side[1]).unwrap().position()
        );
    }

    #[test]
    fn a_record_without_the_current_node_moves_nothing() {
        let t = tree();
        let other = Record::default();
        let mut cursor = RecordCursor::new(&t.record);
        cursor.goto_node(&t.record, t.main[1]);
        assert!(!cursor.go_back(&other));
        assert!(!cursor.go_forward(&other));
        assert!(!cursor.goto(&other, 0));
        assert!(!cursor.goto_node(&other, other.first().id()));
        assert!(!cursor.switch_branch_by_index(&other, 1));
        assert!(!cursor.jump_to_bookmark(&other, ""));
        assert!(!cursor.reset_all_branch_selection(&other));
        assert_eq!(cursor.moves(&other).map(|moves| moves.len()), None);
        assert_eq!(cursor.length(&other), None);
        assert!(cursor.branch_begin(&other).is_none());
        assert_eq!(cursor.current(), t.main[1]);
        // 別の棋譜のノードへは飛ばない。
        assert!(!cursor.goto_node(&t.record, other.first().id()));
        assert_eq!(cursor.current(), t.main[1]);
    }

    #[test]
    fn a_cursor_keeps_working_on_a_later_version_of_the_record() {
        let t = tree();
        let mut cursor = RecordCursor::new(&t.record);
        cursor.goto_node(&t.record, t.side[0]);
        let mut edited = t.record.clone();
        let added = append(&mut edited, t.side[1], "3c3d");
        edited
            .node_mut(t.main[0])
            .unwrap()
            .set_comment("書き足した");
        assert!(cursor.goto(&edited, 4));
        assert_eq!(cursor.current(), added);
        // 前の版には足した手が無い。
        assert!(!cursor.go_back(&t.record));
    }

    #[test]
    fn reset_goes_back_to_the_parent_of_the_shallowest_side_branch() {
        let t = tree();
        let mut cursor = RecordCursor::new(&t.record);
        cursor.goto_node(&t.record, t.side[1]);
        assert!(cursor.reset_all_branch_selection(&t.record));
        assert_eq!(cursor.current(), t.main[0]);
        assert!(cursor.goto(&t.record, 3));
        assert_eq!(cursor.current(), t.main[2]);
    }

    #[test]
    fn special_moves_are_stepped_over_without_changing_the_position() {
        let mut record = Record::default();
        let root = record.first().id();
        let m1 = append(&mut record, root, "7g7f");
        let resign = record
            .append_after(
                m1,
                SpecialMove::from(special_move(SpecialMoveType::Resign)),
                FORCED,
            )
            .unwrap();
        let mut cursor = RecordCursor::new(&record);
        assert!(cursor.goto(&record, 2));
        assert_eq!(cursor.current(), resign);
        assert_eq!(cursor.position(), &record.node(m1).unwrap().position());
        assert!(cursor.sfen().ends_with(" 3"));
        assert!(cursor.go_back(&record));
        assert_eq!(cursor.position(), &record.node(m1).unwrap().position());
    }

    // DIFF-022: tsshogi はしおりまでの手を確認して指し、ここで返らなくなる。
    #[test]
    fn a_bookmark_past_an_invalid_move_is_reached() {
        let mut record = Record::default();
        let root = record.first().id();
        let position = record.first().position();
        let invalid = position
            .create_move(
                crate::moves::MoveFrom::Square(crate::square::Square::new(2, 7)),
                crate::square::Square::new(5, 5),
            )
            .unwrap();
        assert!(!position.clone().do_move(invalid, DoMoveOption::default()));
        let bad = record.append_after(root, invalid, FORCED).unwrap();
        record.node_mut(bad).unwrap().set_bookmark("X");
        let mut cursor = RecordCursor::new(&record);
        assert!(cursor.jump_to_bookmark(&record, "X"));
        assert_eq!(cursor.current(), bad);
    }
}
