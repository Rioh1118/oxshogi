//! 棋譜の中の位置（[`NodePath`]）と、位置から引く問い合わせ。
//!
//! 形と、obs-shogi の `tesuu`・`forkPointers` との対応の理由は `docs/decisions.md` の「位置の型の形を決めたこと」にある。

use super::{Node, NodeId, Record};
use crate::moves::MoveOrSpecialMove;
use crate::position::{DoMoveOption, Position};
use std::error::Error;
use std::fmt;

/// 位置の中の、ある手数で選んだ分岐。
///
/// `branch_index` は最初の分岐が 0。obs-shogi の `forkIndex` は
/// `branch_index - 1` に当たる。1手目が特殊な指し手の分岐も1つに数える。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(rename_all = "camelCase")
)]
pub struct BranchSelection {
    /// 分岐を選んだ手数。1 以上。
    pub ply: usize,
    /// 選んだ分岐の番号。兄弟の中の順で、0 が最初の手。
    pub branch_index: usize,
}

/// 棋譜の中の位置。手数と、最初でない分岐を選んだ手数ごとの選択の並び（`docs/decisions.md` の 4）。
///
/// 選択の無い手数では、最初の分岐を選ぶ。1つの値はルートからの経路1本を指すので、同じ値は、同じ木の同じノードを指す。
/// 版には依らず、棋譜を読み直して同じ木ができれば、同じ所を指す。
// JS から受け取るときは、`NodePath::new` と同じ検査を通す。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(try_from = "NodePathParts")
)]
pub struct NodePath {
    ply: usize,
    // 手数の昇順で、同じ手数は1つ。手数は 1 以上 `ply` 以下、番号は 1 以上。
    selections: Vec<BranchSelection>,
}

impl NodePath {
    /// 開始局面の位置。手数 0 で、選択を持たない。
    pub fn root() -> Self {
        Self::default()
    }

    /// 手数 `ply` と、分岐の選択 `selections` から位置を作る。
    ///
    /// 選択はどの順に渡してもよい。番号 0 の選択は「最初の分岐を選ぶ」で、選ばないのと同じなので持たない。
    ///
    /// # Errors
    ///
    /// 選択の手数が 0 か `ply` を超えるとき [`InvalidNodePathError::SelectionOutOfRange`]、同じ手数の選択が
    /// 2つあるとき [`InvalidNodePathError::DuplicatedPly`]。位置の先の選択を黙って落とすと、渡した値と違う所を指す。
    pub fn new(
        ply: usize,
        selections: impl IntoIterator<Item = BranchSelection>,
    ) -> Result<Self, InvalidNodePathError> {
        let mut held: Vec<BranchSelection> = Vec::new();
        for selection in selections {
            if selection.ply == 0 || selection.ply > ply {
                return Err(InvalidNodePathError::SelectionOutOfRange {
                    selection_ply: selection.ply,
                    path_ply: ply,
                });
            }
            held.push(selection);
        }
        held.sort_by_key(|selection| selection.ply);
        let duplicated = held.windows(2).find_map(|pair| match pair {
            [a, b] if a.ply == b.ply => Some(a.ply),
            _ => None,
        });
        if let Some(ply) = duplicated {
            return Err(InvalidNodePathError::DuplicatedPly { ply });
        }
        held.retain(|selection| selection.branch_index != 0);
        Ok(Self {
            ply,
            selections: held,
        })
    }

    /// 手数。開始局面は 0。
    pub fn ply(&self) -> usize {
        self.ply
    }

    /// 最初でない分岐を選んだ手数の選択を、手数の昇順に返す。
    pub fn selections(&self) -> &[BranchSelection] {
        &self.selections
    }
}

/// JS から受け取った位置の欄。検査の前の値。
#[cfg(feature = "tsify")]
#[derive(serde::Deserialize)]
struct NodePathParts {
    ply: usize,
    selections: Vec<BranchSelection>,
}

#[cfg(feature = "tsify")]
impl TryFrom<NodePathParts> for NodePath {
    type Error = InvalidNodePathError;

    fn try_from(parts: NodePathParts) -> Result<Self, Self::Error> {
        Self::new(parts.ply, parts.selections)
    }
}

/// [`NodePath::new`] に渡した選択が、位置にならない理由。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum InvalidNodePathError {
    /// 選択の手数が 0 か、位置の手数を超える。
    SelectionOutOfRange {
        /// 選択の手数。
        selection_ply: usize,
        /// 位置の手数。
        path_ply: usize,
    },
    /// 同じ手数の選択が2つある。
    DuplicatedPly {
        /// 重なった手数。
        ply: usize,
    },
}

impl fmt::Display for InvalidNodePathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SelectionOutOfRange {
                selection_ply,
                path_ply,
            } => write!(
                f,
                "{selection_ply} 手目の分岐の選択は、{path_ply} 手目までの位置に入らない"
            ),
            Self::DuplicatedPly { ply } => write!(f, "{ply} 手目の分岐の選択が2つある"),
        }
    }
}

impl Error for InvalidNodePathError {}

/// 位置に着かなかったこと。経路の上で着いた一番深いノードと、その先へ進めなかった理由を持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodePathNotFound {
    reached: NodeId,
    kind: NodePathNotFoundKind,
}

impl NodePathNotFound {
    /// 経路の上で着いた一番深いノード。そこから先へ進めなかった。
    pub fn reached(&self) -> NodeId {
        self.reached
    }

    /// 進めなかった理由。
    pub fn kind(&self) -> NodePathNotFoundKind {
        self.kind
    }
}

/// [`NodePathNotFound`] の、進めなかった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(tag = "type", rename_all = "camelCase")
)]
pub enum NodePathNotFoundKind {
    /// 手数 `ply` の手が無い。位置の手数が、その手順の末端より先にある。
    NoMove {
        /// 手の無い手数。
        ply: usize,
    },
    /// 手数 `ply` に、番号 `branch_index` の分岐が無い。
    MissingBranch {
        /// 分岐を選んだ手数。
        ply: usize,
        /// 無かった分岐の番号。
        #[cfg_attr(feature = "tsify", serde(rename = "branchIndex"))]
        branch_index: usize,
    },
}

impl fmt::Display for NodePathNotFound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            NodePathNotFoundKind::NoMove { ply } => write!(f, "{ply} 手目の手が無い"),
            NodePathNotFoundKind::MissingBranch { ply, branch_index } => {
                write!(f, "{ply} 手目に {branch_index} 番の分岐が無い")
            }
        }
    }
}

impl Error for NodePathNotFound {}

impl Record {
    /// 位置 `path` のノード。
    ///
    /// 開始局面から1手ずつ、選択の無い手数は最初の分岐、ある手数はその番号の分岐へ進む。
    ///
    /// # Errors
    ///
    /// 途中で進めなければ [`NodePathNotFound`]。手前で止まったノードを黙って返さず、無い分岐を別の分岐に替えない。
    pub fn find_node(&self, path: &NodePath) -> Result<Node<'_>, NodePathNotFound> {
        let mut node = self.first();
        // 選択は手数の昇順なので、前から1つずつ進めれば、全部で手数と選択の数に比例する。
        let mut selections = path.selections.iter().peekable();
        for ply in 1..=path.ply {
            let not_found = |kind| NodePathNotFound {
                reached: node.id(),
                kind,
            };
            let mut child = node
                .next()
                .ok_or_else(|| not_found(NodePathNotFoundKind::NoMove { ply }))?;
            let branch_index = selections
                .next_if(|selection| selection.ply == ply)
                .map_or(0, |selection| selection.branch_index);
            for _ in 0..branch_index {
                child = child.branch().ok_or_else(|| {
                    not_found(NodePathNotFoundKind::MissingBranch { ply, branch_index })
                })?;
            }
            node = child;
        }
        Ok(node)
    }

    /// 位置 `path` の局面。開始局面から、そこまでの指し手を確認せずに指す。
    ///
    /// # Errors
    ///
    /// 位置に着かなければ [`NodePathNotFound`]（[`Record::find_node`] と同じ）。
    pub fn position_at(&self, path: &NodePath) -> Result<Position, NodePathNotFound> {
        self.find_node(path).map(|node| node.position())
    }

    /// 位置 `path` を通る1本の手順の、開始局面から末端までの全部のノードを、そのノードの局面と組で返す。
    ///
    /// 位置より後は、最初の分岐を辿る。局面は1手ずつ指し進めて求めるので、全部を読んでも手数に比例する。
    ///
    /// # Errors
    ///
    /// 位置に着かなければ [`NodePathNotFound`]（[`Record::find_node`] と同じ）。
    pub fn line_through(&self, path: &NodePath) -> Result<Line<'_>, NodePathNotFound> {
        let target = self.find_node(path)?;
        let mut route = vec![target];
        while let Some(prev) = route.last().and_then(Node::prev) {
            route.push(prev);
        }
        Ok(Line {
            route,
            after: None,
            position: Position::clone(&self.initial_position),
        })
    }

    /// ノード `node` と、その兄弟（同じ局面から指した別の分岐）の全部の行を、最初の分岐から順に返す。
    /// 開始局面のノードを渡せば、その1行だけを返す。版が `node` を持たなければ `None`。
    ///
    /// 行の局面と表示の文字列は、分岐点の局面を開始局面から1度だけ指して求める。兄弟ごとに [`Node::position`] や
    /// [`Node::display_text`] を引くと、兄弟の数だけ開始局面から指し直す。
    pub fn branches_at(&self, node: NodeId) -> Option<Branches<'_>> {
        let target = self.node(node)?;
        let (first, position_before) = match target.prev() {
            Some(parent) => (parent.next(), parent.position()),
            None => (Some(target), Position::clone(&self.initial_position)),
        };
        Some(Branches {
            next_sibling: first,
            position_before,
        })
    }
}

/// [`Record::line_through`] が返すイテレータ。1行ずつ [`LineRow`] を返す。
#[derive(Debug, Clone)]
pub struct Line<'a> {
    // 位置までのノード。末尾が開始局面で、末尾から返す。
    route: Vec<Node<'a>>,
    // 最後に返したノード。位置までを返した後は、その最初の分岐へ進む。
    after: Option<Node<'a>>,
    // 最後に返したノードの局面。
    position: Position,
}

impl<'a> Iterator for Line<'a> {
    type Item = LineRow<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let node = match self.route.pop() {
            Some(node) => node,
            None => self.after?.next()?,
        };
        self.after = Some(node);
        let position_before = self.position.clone();
        if let MoveOrSpecialMove::Move(played) = node.recorded_move() {
            self.position.do_move(*played, REPLAY);
        }
        Some(LineRow {
            node,
            position_before,
            position: self.position.clone(),
        })
    }
}

/// 1本の手順（[`Line`]）の1行。ノードと、そのノードの局面と、その手を指す前の局面を持つ。
#[derive(Debug, Clone)]
pub struct LineRow<'a> {
    node: Node<'a>,
    position_before: Position,
    position: Position,
}

impl<'a> LineRow<'a> {
    /// この行のノード。
    pub fn node(&self) -> Node<'a> {
        self.node
    }

    /// この行のノードの局面（[`Node::position`] と同じ）。
    pub fn position(&self) -> &Position {
        &self.position
    }

    /// この行の手を表示する文字列（[`Node::display_text`] と同じ）。指す前の局面を行が持つので、開始局面から指し直さない。
    pub fn display_text(&self) -> String {
        self.node.display_text_after(&self.position_before)
    }
}

/// [`Record::branches_at`] が返すイテレータ。分岐1つにつき1行の [`LineRow`] を返す。
#[derive(Debug, Clone)]
pub struct Branches<'a> {
    next_sibling: Option<Node<'a>>,
    // 分岐点の局面。どの行も、この局面から自分の手を指す。
    position_before: Position,
}

impl<'a> Iterator for Branches<'a> {
    type Item = LineRow<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let node = self.next_sibling?;
        self.next_sibling = node.branch();
        let mut position = self.position_before.clone();
        if let MoveOrSpecialMove::Move(played) = node.recorded_move() {
            position.do_move(*played, REPLAY);
        }
        Some(LineRow {
            node,
            position_before: self.position_before.clone(),
            position,
        })
    }
}

// 記録された手は、確認せずに指す（R-RULE-002）。
const REPLAY: DoMoveOption = DoMoveOption {
    ignore_validation: true,
};

impl<'a> Node<'a> {
    /// このノードの位置。
    pub fn path(&self) -> NodePath {
        let mut selections = Vec::new();
        let mut node = *self;
        while let Some(prev) = node.prev() {
            let branch_index = node.branch_index();
            if branch_index != 0 {
                selections.push(BranchSelection {
                    ply: node.ply(),
                    branch_index,
                });
            }
            node = prev;
        }
        selections.reverse();
        NodePath {
            ply: self.ply(),
            selections,
        }
    }

    /// このノードの局面の SFEN。手数の欄は 1。
    pub fn sfen(&self) -> String {
        self.position().sfen()
    }

    /// このノードの局面。開始局面から、そこまでの指し手を確認せずに指す。
    pub fn position(&self) -> Position {
        let mut route = vec![*self];
        while let Some(prev) = route.last().and_then(Node::prev) {
            route.push(prev);
        }
        let mut position = Position::clone(&self.record.initial_position);
        for node in route.iter().rev() {
            if let MoveOrSpecialMove::Move(played) = node.recorded_move() {
                position.do_move(*played, REPLAY);
            }
        }
        position
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moves::{special_move, SpecialMove, SpecialMoveType};

    const UNCHECKED: DoMoveOption = DoMoveOption {
        ignore_validation: true,
    };

    fn selection(ply: usize, branch_index: usize) -> BranchSelection {
        BranchSelection { ply, branch_index }
    }

    fn append_usi(record: &mut Record, after: NodeId, usi: &str) -> NodeId {
        let position = record.node(after).unwrap().position();
        let played = position.create_move_by_usi(usi).unwrap();
        record.append_after(after, played, UNCHECKED).unwrap()
    }

    // 3手目に、本譜の ２六歩、1手目が特殊な指し手の変化（不戦勝）、６六歩の3つの分岐を持つ棋譜。
    // obs-shogi#199 の、「不戦勝」の変化の後ろに別の変化が続く形。
    fn record_with_special_branch() -> (Record, [NodeId; 3]) {
        let mut record = Record::default();
        let root = record.first().id();
        let first = append_usi(&mut record, root, "7g7f");
        let second = append_usi(&mut record, first, "3c3d");
        let main = append_usi(&mut record, second, "2g2f");
        append_usi(&mut record, main, "8c8d");
        let win_by_default = record
            .append_after(
                second,
                SpecialMove::from(special_move(SpecialMoveType::WinByDefault)),
                UNCHECKED,
            )
            .unwrap();
        let other = append_usi(&mut record, second, "6g6f");
        append_usi(&mut record, other, "8c8d");
        (record, [main, win_by_default, other])
    }

    #[test]
    fn selections_are_sorted_and_the_first_branch_is_not_held() {
        let path = NodePath::new(5, [selection(4, 1), selection(2, 0), selection(1, 2)]).unwrap();
        assert_eq!(path.selections(), [selection(1, 2), selection(4, 1)]);
        assert_eq!(
            path,
            NodePath::new(5, [selection(1, 2), selection(4, 1)]).unwrap()
        );
        assert_eq!(NodePath::new(0, []).unwrap(), NodePath::root());
    }

    #[test]
    fn a_selection_outside_the_ply_or_a_second_selection_at_a_ply_is_an_error() {
        assert_eq!(
            NodePath::new(3, [selection(4, 1)]),
            Err(InvalidNodePathError::SelectionOutOfRange {
                selection_ply: 4,
                path_ply: 3
            })
        );
        assert_eq!(
            NodePath::new(3, [selection(0, 1)]),
            Err(InvalidNodePathError::SelectionOutOfRange {
                selection_ply: 0,
                path_ply: 3
            })
        );
        assert_eq!(
            NodePath::new(3, [selection(2, 1), selection(2, 0)]),
            Err(InvalidNodePathError::DuplicatedPly { ply: 2 })
        );
    }

    #[test]
    fn a_branch_whose_first_move_is_a_special_move_is_counted_as_a_branch() {
        let (record, [main, win_by_default, other]) = record_with_special_branch();
        let at = |branch_index| NodePath::new(3, [selection(3, branch_index)]).unwrap();
        assert_eq!(record.find_node(&at(0)).unwrap().id(), main);
        assert_eq!(record.find_node(&at(1)).unwrap().id(), win_by_default);
        assert_eq!(record.find_node(&at(2)).unwrap().id(), other);
        assert_eq!(record.node(other).unwrap().path(), at(2));
    }

    #[test]
    fn a_missing_branch_is_not_replaced_by_another_branch() {
        let (record, _) = record_with_special_branch();
        let second = record.first().next().unwrap().next().unwrap();
        let not_found = record
            .find_node(&NodePath::new(4, [selection(3, 3)]).unwrap())
            .unwrap_err();
        assert_eq!(not_found.reached(), second.id());
        assert_eq!(
            not_found.kind(),
            NodePathNotFoundKind::MissingBranch {
                ply: 3,
                branch_index: 3
            }
        );
    }

    #[test]
    fn a_ply_beyond_the_end_of_the_line_is_not_found_at_the_last_node() {
        let (record, [_, win_by_default, other]) = record_with_special_branch();
        let after_special = NodePath::new(4, [selection(3, 1)]).unwrap();
        let not_found = record.find_node(&after_special).unwrap_err();
        assert_eq!(not_found.reached(), win_by_default);
        assert_eq!(not_found.kind(), NodePathNotFoundKind::NoMove { ply: 4 });

        let too_long = NodePath::new(usize::MAX, [selection(3, 2)]).unwrap();
        let not_found = record.find_node(&too_long).unwrap_err();
        let last = record.node(other).unwrap().next().unwrap();
        assert_eq!(not_found.reached(), last.id());
        assert_eq!(not_found.kind(), NodePathNotFoundKind::NoMove { ply: 5 });
        assert!(record.position_at(&too_long).is_err());
        assert!(record.line_through(&too_long).is_err());
    }

    #[test]
    fn the_line_through_a_special_move_ends_there_and_keeps_the_position() {
        let (record, [_, win_by_default, _]) = record_with_special_branch();
        let path = record.node(win_by_default).unwrap().path();
        let rows: Vec<_> = record.line_through(&path).unwrap().collect();
        assert_eq!(rows.len(), 4);
        let last = &rows[3];
        assert_eq!(last.node().id(), win_by_default);
        assert_eq!(last.position().sfen(), rows[2].position().sfen());
    }

    #[test]
    fn the_branches_at_a_node_are_all_its_siblings_in_order_with_their_positions_and_texts() {
        let (record, siblings) = record_with_special_branch();
        for at in siblings {
            let rows: Vec<_> = record.branches_at(at).unwrap().collect();
            let ids: Vec<NodeId> = rows.iter().map(|row| row.node().id()).collect();
            assert_eq!(ids, siblings);
            for row in &rows {
                assert_eq!(row.position(), &row.node().position());
                assert_eq!(row.display_text(), row.node().display_text());
            }
        }
        let rows: Vec<_> = record.branches_at(siblings[0]).unwrap().collect();
        // 特殊な指し手の行は分岐点の局面のまま。指し手の行どうしは局面が違う。
        let parent = rows[0].node().prev().unwrap().position();
        assert_eq!(rows[1].position(), &parent);
        assert_ne!(rows[0].position(), rows[2].position());
    }

    #[test]
    fn the_branches_at_the_start_node_are_that_node_alone() {
        let (record, _) = record_with_special_branch();
        let rows: Vec<_> = record.branches_at(record.first().id()).unwrap().collect();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].node().id(), record.first().id());
        assert_eq!(rows[0].position(), record.initial_position());
        assert_eq!(rows[0].display_text(), record.first().display_text());
    }

    #[test]
    fn the_branches_at_a_node_the_version_does_not_have_are_none() {
        let (record, [main, _, _]) = record_with_special_branch();
        let mut removed = record.clone();
        removed.remove_node(main).unwrap();
        assert!(removed.branches_at(main).is_none());
        assert!(record.branches_at(Record::default().first().id()).is_none());
    }

    #[test]
    fn the_line_through_the_root_follows_the_first_branches_to_the_end() {
        let (record, [main, _, _]) = record_with_special_branch();
        let plies: Vec<usize> = record
            .line_through(&NodePath::root())
            .unwrap()
            .map(|row| row.node().ply())
            .collect();
        assert_eq!(plies, [0, 1, 2, 3, 4]);
        let rows: Vec<_> = record.line_through(&NodePath::root()).unwrap().collect();
        assert_eq!(rows[3].node().id(), main);
    }
}
