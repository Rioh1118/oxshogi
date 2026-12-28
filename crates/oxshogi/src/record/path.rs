//! 棋譜の中の位置と、位置から求める局面と手順。

use super::{Node, NodeId, Record};
use crate::moves::MoveOrSpecialMove;
use crate::position::{DoMoveOption, Position};
use std::error::Error;
use std::fmt;

/// 位置の中の、1つの手数での分岐の選択。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(rename_all = "camelCase")
)]
pub struct BranchSelection {
    /// 手数。1 以上。
    pub ply: usize,
    /// 選んだ分岐の番号。[`Node::branch_index`] と同じく、最初の分岐を 0 とする。
    /// obs-shogi の `forkIndex` は、この値から 1 を引いた値に当たる。
    pub branch_index: usize,
}

/// 棋譜の中のノードの位置。手数と、最初の分岐以外を選んだ箇所の一覧で表す。
///
/// ノードの識別子と異なり、同じ棋譜を読み直しても同じノードを指す（要件 5）。同じ位置を表す値は等しい。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(try_from = "NodePathParts")
)]
pub struct NodePath {
    ply: usize,
    selections: Vec<BranchSelection>,
}

impl NodePath {
    /// 開始局面の位置を返す。
    pub fn root() -> Self {
        Self::default()
    }

    /// 手数と分岐の選択から作る。
    ///
    /// 選択の順序は問わない。番号が 0 の選択は、省いた場合と同じ値になる。
    ///
    /// # Errors
    ///
    /// 選択の手数が 1〜`ply` の範囲にない場合と、同じ手数の選択が2つある場合に返す。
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

    /// 手数。
    pub fn ply(&self) -> usize {
        self.ply
    }

    /// 最初の分岐以外の選択を、手数の順に返す。
    pub fn selections(&self) -> &[BranchSelection] {
        &self.selections
    }
}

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

/// [`NodePath::new`] が受け付けない理由。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum InvalidNodePathError {
    /// 分岐の選択の手数が、1 から位置の手数までの範囲にない。
    SelectionOutOfRange {
        /// 分岐の選択の手数。
        selection_ply: usize,
        /// 位置の手数。
        path_ply: usize,
    },
    /// 同じ手数の分岐の選択が2つある。
    DuplicatedPly {
        /// 重複した手数。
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

/// 位置のノードが棋譜にないこと。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodePathNotFound {
    reached: NodeId,
    kind: NodePathNotFoundKind,
}

impl NodePathNotFound {
    /// 位置に沿って進めた最後のノードの識別子。
    pub fn reached(&self) -> NodeId {
        self.reached
    }

    /// 進めなくなった理由。
    pub fn kind(&self) -> NodePathNotFoundKind {
        self.kind
    }
}

/// 位置に沿って進めなくなった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(tag = "type", rename_all = "camelCase")
)]
pub enum NodePathNotFoundKind {
    /// 次の手がない。
    NoMove {
        /// 手がない手数。
        ply: usize,
    },
    /// 手はあるが、選んだ番号の分岐がない。
    MissingBranch {
        /// 分岐がない手数。
        ply: usize,
        /// 選んだ分岐の番号。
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
    /// 位置のノードを返す。
    ///
    /// # Errors
    ///
    /// 位置のノードがなければ、進めた最後のノードと理由を返す。
    pub fn find_node(&self, path: &NodePath) -> Result<Node<'_>, NodePathNotFound> {
        let mut node = self.first();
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

    /// 位置の局面を返す。
    ///
    /// # Errors
    ///
    /// [`Record::find_node`] と同じ。
    pub fn position_at(&self, path: &NodePath) -> Result<Position, NodePathNotFound> {
        self.find_node(path).map(|node| node.position())
    }

    /// 位置を通る手順を、開始局面から末端まで1行ずつ返す。位置より後は、最初の分岐をたどる。
    ///
    /// 局面を指し進めながら返すので、全部の行を読む時間は手数に比例する（要件 8）。
    ///
    /// # Errors
    ///
    /// [`Record::find_node`] と同じ。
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

    /// `node` と同じ局面から指した全部の手を、`node` も含めて分岐の番号の順に返す。
    ///
    /// 分岐ごとに開始局面から指し直さない。`node` が最初のノードなら、そのノードだけを返す。
    /// `node` がこの棋譜になければ `None` を返す。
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

/// [`Record::line_through`] が返すイテレータ。
#[derive(Debug, Clone)]
pub struct Line<'a> {
    /// 最初のノードから位置のノードまでの、まだ返していないノード。逆順に並ぶ。
    route: Vec<Node<'a>>,
    after: Option<Node<'a>>,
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

/// 手順の1行。ノードと、その手を指した後の局面の組。
#[derive(Debug, Clone)]
pub struct LineRow<'a> {
    node: Node<'a>,
    position_before: Position,
    position: Position,
}

impl<'a> LineRow<'a> {
    /// ノード。
    pub fn node(&self) -> Node<'a> {
        self.node
    }

    /// この手を指した後の局面。
    pub fn position(&self) -> &Position {
        &self.position
    }

    /// 手の日本語の表記を返す。[`Node::display_text`] と異なり、開始局面から指し直さない。
    pub fn display_text(&self) -> String {
        self.node.display_text_after(&self.position_before)
    }
}

/// [`Record::branches_at`] が返すイテレータ。
#[derive(Debug, Clone)]
pub struct Branches<'a> {
    next_sibling: Option<Node<'a>>,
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

/// 棋譜には反則手も記録されるため、合法手かどうかを検査せずに指す（R-RULE-002）。
const REPLAY: DoMoveOption = DoMoveOption {
    ignore_validation: true,
};

impl<'a> Node<'a> {
    /// 棋譜の中の位置を返す。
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

    /// この手を指した後の局面の SFEN を返す。手数の欄は 1 になる。
    pub fn sfen(&self) -> String {
        self.position().sfen()
    }

    /// この手を指した後の局面を返す。開始局面から指し直す。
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

    /// 3手目に、２六歩、特殊な指し手（不戦勝）、６六歩の3つの分岐を持つ棋譜。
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
