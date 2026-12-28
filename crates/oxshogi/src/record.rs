//! 分岐を持つ棋譜の木。

mod cursor;
mod edit;
mod elapsed;
mod known_positions;
mod merge;
mod path;
mod shared_vec;
mod usen;
mod usi;

use crate::color::Color;
use crate::errors::SkippedLine;
use crate::helpers::keyed_entries::KeyedEntries;
use crate::helpers::string::push_line;
use crate::moves::{special_move, MoveOrSpecialMove, SpecialMove, SpecialMoveType};
use crate::position::{DoMoveOption, Position};
use crate::text::{format_move, format_special_move, FormatMoveOptions};
pub use cursor::{GameOutcome, GameRules, RecordCursor};
pub use edit::RecordEditError;
pub use elapsed::ElapsedTotals;
use known_positions::KnownPositions;
pub use merge::{MergeCounts, RecordMergeError};
pub use path::{
    BranchSelection, Branches, InvalidNodePathError, Line, LineRow, NodePath, NodePathNotFound,
    NodePathNotFoundKind,
};
use serde_json::Value;
use shared_vec::SharedVec;
use std::collections::HashSet;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
pub use usen::{import_usen, InvalidUsenError};
pub use usi::{import_usi, next_color_from_usi, InvalidUsiRecordError, UsiFormatOptions};

/// 名前が決まっている見出しのキー。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(rename_all = "camelCase")
)]
pub enum RecordMetadataKey {
    /// 表題
    Title,
    /// 先手の名前
    BlackName,
    /// 後手の名前
    WhiteName,
    /// 下手の名前
    ShitateName,
    /// 上手の名前
    UwateName,
    /// 先手の名前の省略形
    BlackShortName,
    /// 後手の名前の省略形
    WhiteShortName,
    /// 開始日時
    StartDatetime,
    /// 終了日時
    EndDatetime,
    /// 対局日
    Date,
    /// 棋戦
    Tournament,
    /// 戦型
    Strategy,
    /// 持ち時間
    TimeLimit,
    /// 先手の持ち時間
    BlackTimeLimit,
    /// 後手の持ち時間
    WhiteTimeLimit,
    /// 秒読み
    Byoyomi,
    /// 消費時間
    TimeSpent,
    /// 最大手数
    MaxMoves,
    /// 持将棋の規則
    Jishogi,
    /// 場所
    Place,
    /// 掲載
    PostedOn,
    /// 備考
    Note,
    /// 記録係
    Scorekeeper,
    /// 作品番号
    OpusNo,
    /// 作品名
    OpusName,
    /// 作者
    Author,
    /// 発表誌
    PublishedBy,
    /// 発表年月
    PublishedAt,
    /// 出典
    Source,
    /// 詰将棋の手数
    Length,
    /// 完全性
    Integrity,
    /// 分類
    Category,
    /// 受賞
    Award,
}

/// 棋譜の見出し。
///
/// 名前が決まっているキーと、それ以外のキーを別に持つ。どちらも追加した順に並ぶ。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify)
)]
pub struct RecordMetadata {
    standard: Vec<(RecordMetadataKey, String)>,
    #[cfg_attr(feature = "tsify", tsify(type = "[string, string][]"))]
    custom: KeyedEntries,
}

impl RecordMetadata {
    /// 空の見出しを作る。
    pub fn new() -> Self {
        Self::default()
    }

    /// 値がある、名前が決まっているキーを、追加した順に返す。
    pub fn standard_metadata_keys(&self) -> impl Iterator<Item = RecordMetadataKey> + '_ {
        self.standard.iter().map(|(key, _)| *key)
    }

    /// 名前が決まっているキーの値を返す。
    pub fn standard_metadata(&self, key: RecordMetadataKey) -> Option<&str> {
        self.standard
            .iter()
            .find(|(held, _)| *held == key)
            .map(|(_, value)| value.as_str())
    }

    /// 名前が決まっているキーの値を変更する。空の文字列を渡すと、キーを削除する。
    pub fn set_standard_metadata(&mut self, key: RecordMetadataKey, value: impl Into<String>) {
        set_entry(&mut self.standard, key, value.into());
    }

    /// 名前が決まっていないキーを、追加した順に返す。
    pub fn custom_metadata_keys(&self) -> impl Iterator<Item = &str> + '_ {
        self.custom.iter().map(|(key, _)| key)
    }

    /// 名前が決まっていないキーの値を返す。
    pub fn custom_metadata(&self, key: &str) -> Option<&str> {
        self.custom.get(key)
    }

    /// 名前が決まっていないキーの値を変更する。空の文字列を渡すと、キーを削除する。
    pub fn set_custom_metadata(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let (key, value) = (key.into(), value.into());
        if value.is_empty() {
            self.custom.remove(&key);
        } else {
            self.custom.insert(key, value);
        }
    }
}

fn set_entry(
    entries: &mut Vec<(RecordMetadataKey, String)>,
    key: RecordMetadataKey,
    value: String,
) {
    let held = entries.iter().position(|(held, _)| *held == key);
    match (held, value.is_empty()) {
        (Some(at), true) => {
            entries.remove(at);
        }
        (Some(at), false) => {
            if let Some(entry) = entries.get_mut(at) {
                entry.1 = value;
            }
        }
        (None, true) => {}
        (None, false) => entries.push((key, value)),
    }
}

/// 先手の名前を返す。なければ、省略形、下手の名前の順に探す。
pub fn black_player_name(metadata: &RecordMetadata) -> Option<&str> {
    first_named(
        metadata,
        [
            RecordMetadataKey::BlackName,
            RecordMetadataKey::BlackShortName,
            RecordMetadataKey::ShitateName,
        ],
    )
}

/// 後手の名前を返す。なければ、省略形、上手の名前の順に探す。
pub fn white_player_name(metadata: &RecordMetadata) -> Option<&str> {
    first_named(
        metadata,
        [
            RecordMetadataKey::WhiteName,
            RecordMetadataKey::WhiteShortName,
            RecordMetadataKey::UwateName,
        ],
    )
}

/// 先手の名前の省略形を返す。なければ、先手の名前、下手の名前の順に探す。
pub fn black_player_name_prefer_short(metadata: &RecordMetadata) -> Option<&str> {
    first_named(
        metadata,
        [
            RecordMetadataKey::BlackShortName,
            RecordMetadataKey::BlackName,
            RecordMetadataKey::ShitateName,
        ],
    )
}

/// 後手の名前の省略形を返す。なければ、後手の名前、上手の名前の順に探す。
pub fn white_player_name_prefer_short(metadata: &RecordMetadata) -> Option<&str> {
    first_named(
        metadata,
        [
            RecordMetadataKey::WhiteShortName,
            RecordMetadataKey::WhiteName,
            RecordMetadataKey::UwateName,
        ],
    )
}

fn first_named(metadata: &RecordMetadata, keys: [RecordMetadataKey; 3]) -> Option<&str> {
    keys.into_iter()
        .find_map(|key| metadata.standard_metadata(key))
}

/// 棋譜のノードを指す識別子。
///
/// 棋譜を複製しても、編集しても、同じノードを指す。削除したノードの識別子が、別のノードを指すことはない。
/// JS では文字列になり、`===` と `Map` のキーで比べられる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId {
    /// 0 は最初のノード。1 以上は `Record::nodes` の位置に 1 を加えた値。
    index: u32,
    /// プロセスの中で重複しない番号。複製した棋譜にそれぞれ加えたノードを区別する。
    serial: u64,
}

#[cfg(feature = "tsify")]
impl serde::Serialize for NodeId {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&format_args!("{}.{}", self.index, self.serial))
    }
}

#[cfg(feature = "tsify")]
impl<'de> serde::Deserialize<'de> for NodeId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.split_once('.')
            .and_then(|(index, serial)| {
                Some(Self {
                    index: index.parse().ok()?,
                    serial: serial.parse().ok()?,
                })
            })
            // `+1.2` や `01.2` のように、書き手が書かない形を読まない。
            .filter(|id| format!("{}.{}", id.index, id.serial) == text)
            .ok_or_else(|| serde::de::Error::custom(format!("not a NodeId: {text:?}")))
    }
}

#[cfg(feature = "tsify")]
// tsify の derive が生成するコードと同じ形を、手で書く。
const _: () = {
    use wasm_bindgen::prelude::wasm_bindgen;

    #[wasm_bindgen]
    extern "C" {
        #[derive(Clone)]
        #[wasm_bindgen(typescript_type = "NodeId")]
        pub type JsType;
    }

    impl tsify::Tsify for NodeId {
        type JsType = JsType;
        const DECL: &'static str = "export type NodeId = string;";
    }

    #[wasm_bindgen(typescript_custom_section)]
    const NODE_ID_DECL: &'static str = "export type NodeId = string;";
};

static NEXT_SERIAL: AtomicU64 = AtomicU64::new(0);

fn next_serial() -> u64 {
    NEXT_SERIAL.fetch_add(1, Ordering::Relaxed)
}

/// `prev`、`next`、`branch` は `NodeId::index`。`next` は最初の子、`branch` は次の兄弟を指す。
#[derive(Debug, Clone)]
struct NodeData {
    serial: u64,
    ply: usize,
    prev: Option<u32>,
    next: Option<u32>,
    branch: Option<u32>,
    next_color: Color,
    recorded_move: MoveOrSpecialMove,
    is_check: bool,
    comment: String,
    bookmark: String,
    custom_data: Option<Value>,
    elapsed_ms: f64,
}

impl NodeData {
    fn root(position: &Position) -> Self {
        Self {
            serial: next_serial(),
            ply: 0,
            prev: None,
            next: None,
            branch: None,
            next_color: position.color(),
            recorded_move: SpecialMove::from(special_move(SpecialMoveType::Start)).into(),
            is_check: false,
            comment: String::new(),
            bookmark: String::new(),
            custom_data: None,
            elapsed_ms: 0.0,
        }
    }
}

/// 開始局面、見出し、指し手の木の組。
///
/// 複製は、変更していない部分を元の棋譜と共有する（要件 7）。
#[derive(Debug, Clone)]
pub struct Record {
    metadata: Arc<RecordMetadata>,
    initial_position: Arc<Position>,
    root: Arc<NodeData>,
    nodes: SharedVec<NodeData>,
    known_positions: KnownPositions,
}

impl Default for Record {
    fn default() -> Self {
        Self::new(Position::new())
    }
}

impl Record {
    /// 開始局面だけを持つ棋譜を作る。
    pub fn new(initial_position: Position) -> Self {
        Self {
            metadata: Arc::new(RecordMetadata::new()),
            root: Arc::new(NodeData::root(&initial_position)),
            initial_position: Arc::new(initial_position),
            nodes: SharedVec::default(),
            known_positions: KnownPositions::default(),
        }
    }

    /// 見出し。
    pub fn metadata(&self) -> &RecordMetadata {
        &self.metadata
    }

    /// 見出しを置き換える。
    pub fn set_metadata(&mut self, metadata: RecordMetadata) {
        self.metadata = Arc::new(metadata);
    }

    /// 開始局面。
    pub fn initial_position(&self) -> &Position {
        &self.initial_position
    }

    /// 開始局面を表す、最初のノードを返す。
    pub fn first(&self) -> Node<'_> {
        Node {
            record: self,
            index: 0,
            data: &self.root,
        }
    }

    /// 見出しと全部の指し手を削除する。`initial_position` を渡すと、開始局面も置き換える。
    pub fn clear(&mut self, initial_position: Option<Position>) {
        let initial_position =
            initial_position.map_or_else(|| Arc::clone(&self.initial_position), Arc::new);
        *self = Self {
            metadata: Arc::new(RecordMetadata::new()),
            root: Arc::new(NodeData::root(&initial_position)),
            initial_position,
            nodes: SharedVec::default(),
            known_positions: KnownPositions::default(),
        };
    }

    /// 識別子のノードを返す。この棋譜になければ `None` を返す。
    pub fn node(&self, id: NodeId) -> Option<Node<'_>> {
        self.node_at(id.index)
            .filter(|node| node.data.serial == id.serial)
    }

    /// 変更できるノードを返す。この棋譜になければ `None` を返す。
    pub fn node_mut(&mut self, id: NodeId) -> Option<NodeMut<'_>> {
        self.node(id)?;
        Some(NodeMut { record: self, id })
    }

    /// `node` の次の手を加え、加えたノードの識別子を返す。
    ///
    /// 同じ手が既にあれば、加えずにそのノードを返す。`node` が特殊な指し手なら、その前のノードの次に加える。
    /// `node` がこの棋譜にない場合と、指せない手の場合は `None` を返す。
    pub fn append_after(
        &mut self,
        node: NodeId,
        recorded_move: impl Into<MoveOrSpecialMove>,
        option: DoMoveOption,
    ) -> Option<NodeId> {
        let recorded_move = recorded_move.into();
        let parent = Self::append_parent(self.node(node)?);
        let mut position = self.position_to_append_after(parent)?;
        if let MoveOrSpecialMove::Move(played) = &recorded_move {
            if !position.do_move(*played, option) {
                return None;
            }
        }
        let appended = self.insert_child(parent, recorded_move, &position)?;
        let ply = self.data(appended.index)?.ply;
        self.known_positions.keep(ply, appended, position);
        Some(appended)
    }

    /// 特殊な指し手の後には手を続けられないため、その前のノードを親にする。
    fn append_parent(target: Node<'_>) -> u32 {
        match (target.data.prev, &target.data.recorded_move) {
            (Some(prev), MoveOrSpecialMove::Special(_)) => prev,
            _ => target.index,
        }
    }

    /// `after` は `recorded_move` を指した後の局面。`None` を返すときは、棋譜を変えない。
    fn insert_child(
        &mut self,
        parent: u32,
        recorded_move: MoveOrSpecialMove,
        after: &Position,
    ) -> Option<NodeId> {
        let parent_data = self.data(parent)?;
        let ply = parent_data.ply + 1;
        let mut last_child = None;
        let mut child = parent_data.next;
        while let Some(index) = child {
            let data = self.data(index)?;
            if data.recorded_move == recorded_move {
                return Some(NodeId {
                    index,
                    serial: data.serial,
                });
            }
            last_child = Some(index);
            child = data.branch;
        }

        let index = u32::try_from(self.nodes.len() + 1).ok()?;
        let is_check = matches!(recorded_move, MoveOrSpecialMove::Move(_)) && after.is_checked();
        let data = NodeData {
            serial: next_serial(),
            ply,
            prev: Some(parent),
            next: None,
            branch: None,
            next_color: after.color(),
            recorded_move,
            is_check,
            comment: String::new(),
            bookmark: String::new(),
            custom_data: None,
            elapsed_ms: 0.0,
        };
        let appended = NodeId {
            index,
            serial: data.serial,
        };
        let link = match last_child {
            None => &mut self.data_mut(parent)?.next,
            Some(sibling) => &mut self.data_mut(sibling)?.branch,
        };
        *link = Some(index);
        self.nodes.push(data);
        Some(appended)
    }

    /// しおりの名前を、[`Record::iter`] の順に重複なく返す。
    pub fn bookmarks(&self) -> Vec<&str> {
        let mut found: Vec<&str> = Vec::new();
        let mut seen: HashSet<&str> = HashSet::new();
        for node in self.iter() {
            let bookmark = node.bookmark();
            if !bookmark.is_empty() && seen.insert(bookmark) {
                found.push(bookmark);
            }
        }
        found
    }

    /// 全部のノードを、最初のノードから深さ優先で返す。分岐は番号の順にたどる。
    pub fn iter(&self) -> RecordIter<'_> {
        RecordIter {
            record: self,
            next: Some(0),
        }
    }

    fn data(&self, index: u32) -> Option<&NodeData> {
        match index.checked_sub(1) {
            None => Some(&self.root),
            Some(at) => self.nodes.get(at as usize),
        }
    }

    fn data_mut(&mut self, index: u32) -> Option<&mut NodeData> {
        match index.checked_sub(1) {
            None => Some(Arc::make_mut(&mut self.root)),
            Some(at) => self.nodes.get_mut(at as usize),
        }
    }

    fn node_at(&self, index: u32) -> Option<Node<'_>> {
        Some(Node {
            record: self,
            index,
            data: self.data(index)?,
        })
    }

    /// `index` の局面を返す。途中の局面を記憶し、次に手を加えるときに使う。
    fn position_to_append_after(&mut self, index: u32) -> Option<Position> {
        let mut path = Vec::new();
        let mut at = index;
        let mut position = loop {
            let data = self.data(at)?;
            let id = NodeId {
                index: at,
                serial: data.serial,
            };
            if let Some(known) = self.known_positions.get(data.ply, id) {
                break known.clone();
            }
            path.push(id);
            match data.prev {
                Some(prev) => at = prev,
                None => break Position::clone(&self.initial_position),
            }
        };
        let replay = DoMoveOption {
            ignore_validation: true,
        };
        for &step in path.iter().rev() {
            let data = self.data(step.index)?;
            if let MoveOrSpecialMove::Move(played) = data.recorded_move {
                position.do_move(played, replay);
            }
            let ply = data.ply;
            self.known_positions.keep(ply, step, position.clone());
        }
        Some(position)
    }
}

/// [`Record::iter`] が返すイテレータ。
#[derive(Debug, Clone)]
pub struct RecordIter<'a> {
    record: &'a Record,
    next: Option<u32>,
}

impl<'a> Iterator for RecordIter<'a> {
    type Item = Node<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let current = self.record.node_at(self.next?)?;
        self.next = current.data.next.or_else(|| {
            let mut data = current.data;
            loop {
                if let Some(branch) = data.branch {
                    return Some(branch);
                }
                data = self.record.data(data.prev?)?;
            }
        });
        Some(current)
    }
}

/// 棋譜の木のノード。1つの手と、その手に付く情報を持つ。
#[derive(Clone, Copy)]
pub struct Node<'a> {
    record: &'a Record,
    index: u32,
    data: &'a NodeData,
}

impl fmt::Debug for Node<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Node")
            .field("id", &self.id())
            .field("ply", &self.data.ply)
            .field("recorded_move", &self.data.recorded_move)
            .finish_non_exhaustive()
    }
}

impl<'a> Node<'a> {
    /// 識別子。
    pub fn id(&self) -> NodeId {
        NodeId {
            index: self.index,
            serial: self.data.serial,
        }
    }

    /// 前の手のノードを返す。最初のノードなら `None` を返す。
    pub fn prev(&self) -> Option<Node<'a>> {
        self.record.node_at(self.data.prev?)
    }

    /// 次の手のうち、最初の分岐のノードを返す。
    pub fn next(&self) -> Option<Node<'a>> {
        self.record.node_at(self.data.next?)
    }

    /// 同じ局面から指した、次の分岐のノードを返す。
    pub fn branch(&self) -> Option<Node<'a>> {
        self.record.node_at(self.data.branch?)
    }

    /// コメント。なければ空の文字列。
    pub fn comment(&self) -> &'a str {
        &self.data.comment
    }

    /// しおりの名前。なければ空の文字列。
    pub fn bookmark(&self) -> &'a str {
        &self.data.bookmark
    }

    /// ライブラリの利用者が付けたデータ。
    pub fn custom_data(&self) -> Option<&'a Value> {
        self.data.custom_data.as_ref()
    }

    /// 手数。最初のノードは 0。
    pub fn ply(&self) -> usize {
        self.data.ply
    }

    /// 同じ局面から指した手の中での番号。最初の分岐と、最初のノードは 0。
    ///
    /// 前の分岐を数えるため、分岐の数に比例する時間がかかる。
    pub fn branch_index(&self) -> usize {
        let Some(parent) = self.prev() else {
            return 0;
        };
        let mut siblings = parent.next();
        let mut count = 0;
        while let Some(sibling) = siblings {
            if sibling.index == self.index {
                break;
            }
            count += 1;
            siblings = sibling.branch();
        }
        count
    }

    /// この手を指した後の手番。特殊な指し手は手番を変えない。
    pub fn next_color(&self) -> Color {
        self.data.next_color
    }

    /// 指し手または特殊な指し手。
    pub fn recorded_move(&self) -> &'a MoveOrSpecialMove {
        &self.data.recorded_move
    }

    /// 手の日本語の表記（`☗７六歩`、`投了`）を返す。最初のノードでは `開始局面` を返す。
    ///
    /// 開始局面から指し直すため、多くのノードの表記が必要なら [`LineRow::display_text`] を使う。
    pub fn display_text(&self) -> String {
        match (self.recorded_move(), self.prev()) {
            (MoveOrSpecialMove::Move(_), Some(prev)) => self.display_text_after(&prev.position()),
            _ => self.display_text_after(&self.record.initial_position),
        }
    }

    /// `before` はこの手を指す前の局面。
    pub(crate) fn display_text_after(&self, before: &Position) -> String {
        let prev = self.prev();
        match self.recorded_move() {
            MoveOrSpecialMove::Move(played) => {
                let last_move = prev.and_then(|prev| match prev.recorded_move() {
                    MoveOrSpecialMove::Move(last) => Some(*last),
                    MoveOrSpecialMove::Special(_) => None,
                });
                let options = FormatMoveOptions {
                    last_move,
                    compatible: false,
                };
                format_move(before, *played, options)
            }
            MoveOrSpecialMove::Special(special) => {
                format_special_move(special, prev.map(|prev| prev.next_color()))
            }
        }
    }

    /// この手の消費時間と、この手を指した側の合計の消費時間を `M:SS / HH:MM:SS` で返す。
    ///
    /// 前の手をたどって合計する。多くのノードで必要なら [`ElapsedTotals`] を使う。
    pub fn time_text(&self) -> String {
        ElapsedTotals::new(self.record).time_text(*self)
    }

    /// この手が王手なら真を返す。特殊な指し手は偽になる。
    pub fn is_check(&self) -> bool {
        self.data.is_check
    }

    /// 同じ局面から指した手が他にもあるなら真を返す。
    pub fn has_branch(&self) -> bool {
        self.prev()
            .and_then(|parent| parent.next())
            .and_then(|first| first.branch())
            .is_some()
    }

    /// 最初の分岐なら真を返す。最初のノードも真になる。
    pub fn is_first_branch(&self) -> bool {
        match self.prev() {
            None => true,
            Some(parent) => parent.data.next == Some(self.index),
        }
    }

    /// この後に指し手がなければ真を返す。特殊な指し手は、指し手として数えない。
    pub fn is_last_move(&self) -> bool {
        let mut child = self.next();
        while let Some(node) = child {
            if matches!(node.data.recorded_move, MoveOrSpecialMove::Move(_)) {
                return false;
            }
            child = node.branch();
        }
        true
    }

    /// この手の消費時間（ミリ秒）。
    pub fn elapsed_ms(&self) -> f64 {
        self.data.elapsed_ms
    }

    /// この手を指した側の、この手までの消費時間の合計（ミリ秒）を返す。
    ///
    /// 前の手をたどって合計する。多くのノードで必要なら [`ElapsedTotals`] を使う。
    pub fn total_elapsed_ms(&self) -> f64 {
        ElapsedTotals::new(self.record).total_elapsed_ms(*self)
    }
}

/// 手に付く情報を変更できるノード。
#[derive(Debug)]
pub struct NodeMut<'a> {
    record: &'a mut Record,
    id: NodeId,
}

impl NodeMut<'_> {
    /// 識別子。
    pub fn id(&self) -> NodeId {
        self.id
    }

    /// コメントを変更する。
    pub fn set_comment(&mut self, comment: impl Into<String>) {
        if let Some(data) = self.record.data_mut(self.id.index) {
            data.comment = comment.into();
        }
    }

    /// コメントの末尾に1行加える。
    pub(crate) fn push_comment_line(&mut self, line: &str) {
        if let Some(data) = self.record.data_mut(self.id.index) {
            push_line(&mut data.comment, line);
        }
    }

    /// しおりの名前を変更する。空の文字列は、しおりがないことを表す。
    pub fn set_bookmark(&mut self, bookmark: impl Into<String>) {
        if let Some(data) = self.record.data_mut(self.id.index) {
            data.bookmark = bookmark.into();
        }
    }

    /// 利用者のデータを変更する。
    pub fn set_custom_data(&mut self, custom_data: Option<Value>) {
        if let Some(data) = self.record.data_mut(self.id.index) {
            data.custom_data = custom_data;
        }
    }

    /// 消費時間（ミリ秒）を変更する。
    pub fn set_elapsed_ms(&mut self, elapsed_ms: f64) {
        if let Some(data) = self.record.data_mut(self.id.index) {
            data.elapsed_ms = elapsed_ms;
        }
    }
}

/// 行で読む形式を読んだ結果。
#[derive(Debug, Clone)]
pub struct ImportedRecord {
    /// 読んだ棋譜。
    pub record: Record,
    /// 書かれたとおりに棋譜へ反映できなかった行（要件 3）。行番号の順に並ぶ。
    pub skipped_lines: Vec<SkippedLine>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moves::any_special_move;
    use crate::position::InitialPositionSfen;

    const UNCHECKED: DoMoveOption = DoMoveOption {
        ignore_validation: true,
    };

    fn played(position: &Position, usi: &str) -> MoveOrSpecialMove {
        position.create_move_by_usi(usi).unwrap().into()
    }

    fn long_record(count: usize) -> Record {
        let mut record = Record::default();
        let mut position = Position::new();
        let mut last = record.first().id();
        let shuttle = ["5i4h", "5a4b", "4h5i", "4b5a"];
        for usi in shuttle.iter().cycle().take(count) {
            let next = played(&position, usi);
            if let MoveOrSpecialMove::Move(m) = next {
                position.do_move(m, UNCHECKED);
            }
            last = record.append_after(last, next, UNCHECKED).unwrap();
        }
        record
    }

    fn snapshot(record: &Record) -> Vec<(NodeId, MoveOrSpecialMove, String, f64)> {
        record
            .iter()
            .map(|node| {
                (
                    node.id(),
                    node.recorded_move().clone(),
                    node.comment().to_owned(),
                    node.elapsed_ms(),
                )
            })
            .collect()
    }

    #[test]
    fn a_clone_copies_no_node_however_many_moves_the_record_has() {
        for count in [1, 100_000] {
            let record = long_record(count);
            let copy = record.clone();
            assert!(copy.nodes.shares_root_with(&record.nodes), "{count}");
            assert!(Arc::ptr_eq(&copy.root, &record.root));
            assert_eq!(copy.iter().count(), count + 1);
        }
    }

    #[test]
    fn appending_to_a_new_version_leaves_the_previous_version_unchanged() {
        let previous = long_record(10_000);
        let before = snapshot(&previous);
        let mut next = previous.clone();
        let last = next.iter().last().unwrap().id();
        let first = next.first().id();
        next.append_after(
            last,
            SpecialMove::from(special_move(SpecialMoveType::Resign)),
            UNCHECKED,
        )
        .unwrap();
        let branch = played(&Position::new(), "2g2f");
        next.append_after(first, branch, DoMoveOption::default())
            .unwrap();
        next.node_mut(first)
            .unwrap()
            .set_comment("新しい版だけのコメント");

        assert_eq!(snapshot(&previous), before);
        assert_eq!(next.iter().count(), before.len() + 2);
        assert_eq!(previous.first().comment(), "");
        let (shared, leaves) = previous.nodes.shared_leaves(&next.nodes);
        assert!(leaves - shared <= 2, "{shared} / {leaves}");
    }

    #[test]
    fn a_move_after_a_special_move_is_appended_as_its_sibling() {
        let mut record = Record::default();
        let first = record.first().id();
        let opening = record
            .append_after(
                first,
                played(&Position::new(), "7g7f"),
                DoMoveOption::default(),
            )
            .unwrap();
        let resign = record
            .append_after(
                opening,
                SpecialMove::from(special_move(SpecialMoveType::Resign)),
                DoMoveOption::default(),
            )
            .unwrap();
        let mut position = Position::new();
        position.do_move(
            position.create_move_by_usi("7g7f").unwrap(),
            DoMoveOption::default(),
        );
        let reply = record
            .append_after(resign, played(&position, "3c3d"), DoMoveOption::default())
            .unwrap();

        let reply = record.node(reply).unwrap();
        assert_eq!(reply.prev().unwrap().id(), opening);
        assert_eq!(reply.ply(), 2);
        assert_eq!(reply.branch_index(), 1);
    }

    #[test]
    fn appending_a_move_that_is_already_there_returns_that_node() {
        let mut record = Record::default();
        let first = record.first().id();
        let opening = played(&Position::new(), "7g7f");
        let added = record
            .append_after(first, opening.clone(), DoMoveOption::default())
            .unwrap();
        let again = record
            .append_after(first, opening, DoMoveOption::default())
            .unwrap();
        assert_eq!(again, added);
        assert_eq!(record.iter().count(), 2);
    }

    #[test]
    fn a_move_that_cannot_be_played_is_not_appended() {
        let mut record = Record::default();
        let first = record.first().id();
        let mut position = Position::new();
        position.do_move(position.create_move_by_usi("7g7f").unwrap(), UNCHECKED);
        // 先手番の開始局面で、後手の手を指す。
        let wrong_turn = played(&position, "3c3d");
        assert_eq!(
            record.append_after(first, wrong_turn.clone(), DoMoveOption::default()),
            None
        );
        assert_eq!(record.iter().count(), 1);
        assert!(record.append_after(first, wrong_turn, UNCHECKED).is_some());
    }

    #[test]
    fn a_node_id_of_another_record_or_a_diverged_version_finds_nothing() {
        let mut base = Record::default();
        let first = base.first().id();
        let mut one = base.clone();
        let mut other = base.clone();
        let in_one = one
            .append_after(first, played(&Position::new(), "7g7f"), UNCHECKED)
            .unwrap();
        let in_other = other
            .append_after(first, played(&Position::new(), "2g2f"), UNCHECKED)
            .unwrap();

        assert!(other.node(in_one).is_none());
        assert!(one.node(in_other).is_none());
        assert!(base.node_mut(in_one).is_none());
        assert_eq!(
            base.append_after(in_one, played(&Position::new(), "2g2f"), UNCHECKED),
            None
        );
        assert!(Record::default().node(first).is_none());
        assert!(one.node(first).is_some());
    }

    #[test]
    fn a_node_that_gives_check_and_the_side_to_move_are_kept() {
        let mut record = Record::new(Position::from_sfen("4k4/9/9/9/9/9/9/9/4K4 b G 1").unwrap());
        let first = record.first().id();
        let checking = record
            .append_after(
                first,
                played(record.initial_position(), "G*5b"),
                DoMoveOption::default(),
            )
            .unwrap();
        let special = record
            .append_after(
                checking,
                SpecialMove::from(any_special_move("封じ手")),
                DoMoveOption::default(),
            )
            .unwrap();
        let checking = record.node(checking).unwrap();
        assert!(checking.is_check());
        assert_eq!(checking.next_color(), Color::White);
        assert_eq!(record.node(special).unwrap().next_color(), Color::White);
        assert!(!record.node(special).unwrap().is_check());
    }

    #[test]
    fn clear_keeps_the_initial_position_unless_another_is_given() {
        let handicap = Position::from_sfen(InitialPositionSfen::HANDICAP_ROOK).unwrap();
        let mut record = Record::new(handicap.clone());
        let first = record.first().id();
        record.append_after(first, SpecialMove::from(any_special_move("x")), UNCHECKED);
        record.clear(None);
        assert_eq!(record.initial_position(), &handicap);
        assert_eq!(record.iter().count(), 1);
        record.clear(Some(Position::new()));
        assert_eq!(record.initial_position(), &Position::new());
        assert_eq!(record.first().next_color(), Color::Black);
    }

    #[test]
    fn a_negative_zero_elapsed_time_stays_negative_zero_in_the_total() {
        let mut record = Record::default();
        let first = record.first().id();
        let opening = record
            .append_after(first, played(&Position::new(), "7g7f"), UNCHECKED)
            .unwrap();
        record.node_mut(opening).unwrap().set_elapsed_ms(-0.0);
        let total = record.node(opening).unwrap().total_elapsed_ms();
        assert!(total == 0.0 && total.is_sign_negative());
    }

    #[test]
    fn bookmarks_named_like_object_prototype_members_are_kept() {
        let mut record = Record::default();
        let first = record.first().id();
        let opening = record
            .append_after(first, played(&Position::new(), "7g7f"), UNCHECKED)
            .unwrap();
        record.node_mut(first).unwrap().set_bookmark("toString");
        record.node_mut(opening).unwrap().set_bookmark("__proto__");
        assert_eq!(record.bookmarks(), ["toString", "__proto__"]);
    }

    #[test]
    fn a_record_can_be_sent_to_and_shared_between_threads() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Record>();
        assert_send_sync::<NodeId>();
    }

    #[test]
    fn setting_an_existing_key_keeps_its_place_and_an_empty_value_removes_it() {
        let mut metadata = RecordMetadata::new();
        metadata.set_standard_metadata(RecordMetadataKey::Title, "a");
        metadata.set_standard_metadata(RecordMetadataKey::Date, "b");
        metadata.set_standard_metadata(RecordMetadataKey::Title, "c");
        assert_eq!(
            metadata.standard_metadata_keys().collect::<Vec<_>>(),
            [RecordMetadataKey::Title, RecordMetadataKey::Date]
        );
        assert_eq!(
            metadata.standard_metadata(RecordMetadataKey::Title),
            Some("c")
        );
        metadata.set_standard_metadata(RecordMetadataKey::Title, "");
        assert_eq!(metadata.standard_metadata(RecordMetadataKey::Title), None);
        assert_eq!(metadata.standard_metadata_keys().count(), 1);
    }

    /// 加えたノードの識別子を順に返す。
    fn append_usis(record: &mut Record, after: NodeId, usis: &[&str]) -> Vec<NodeId> {
        let mut ids = Vec::new();
        let mut last = after;
        for usi in usis {
            let position = record.node(last).unwrap().position();
            last = record
                .append_after(last, played(&position, usi), UNCHECKED)
                .unwrap();
            ids.push(last);
        }
        ids
    }

    /// R-RULE-006
    #[test]
    fn the_first_move_of_a_handicap_record_is_displayed_for_white() {
        let mut record =
            Record::new(Position::from_sfen(InitialPositionSfen::HANDICAP_2PIECES).unwrap());
        let root = record.first().id();
        let ids = append_usis(&mut record, root, &["3c3d", "7g7f", "6a5b"]);
        let texts: Vec<String> = ids
            .iter()
            .map(|id| record.node(*id).unwrap().display_text())
            .collect();
        assert_eq!(texts, ["☖３四歩", "☗７六歩", "☖５二金右"]);
        assert_eq!(record.first().display_text(), "開始局面");
    }

    /// 投了の後に加えた手は、投了の分岐になる。「同」は、投了ではなく、その前の指し手と比べて決める。
    #[test]
    fn a_move_appended_after_a_special_move_is_displayed_from_its_previous_move() {
        let mut record = Record::default();
        let root = record.first().id();
        let capture = append_usis(&mut record, root, &["7g7f", "3c3d", "8h2b+"])[2];
        let resign = record
            .append_after(
                capture,
                SpecialMove::from(special_move(SpecialMoveType::Resign)),
                UNCHECKED,
            )
            .unwrap();
        let recapture = append_usis(&mut record, resign, &["3a2b"])[0];
        let recapture = record.node(recapture).unwrap();
        assert_eq!(recapture.prev().unwrap().id(), capture);
        assert_eq!(recapture.display_text(), "☖同　銀");
        assert_eq!(record.node(resign).unwrap().display_text(), "投了");
    }
}
