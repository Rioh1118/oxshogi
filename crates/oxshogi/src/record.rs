//! 棋譜。分岐を持つ指し手の木（[`Record`]・[`Node`]）と、見出し（[`RecordMetadata`]）と、今の手（[`RecordCursor`]）と、編集（[`Record::append`] など）と、
//! 合流と切り出し（[`Record::merge`]・[`RecordCursor::subtree`] など）と、
//! 棋譜の USI の読み書き（[`import_usi`]・[`RecordCursor::usi`]）と、USEN の読み書き（[`import_usen`]・[`RecordCursor::usen`]）。
//!
//! 木の持ち方の理由は `docs/decisions.md` の「木の型の形を決めたこと」にある。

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
    BranchSelection, InvalidNodePathError, Line, LineRow, NodePath, NodePathNotFound,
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

/// 見出しの標準のキー。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(rename_all = "camelCase")
)]
pub enum RecordMetadataKey {
    /// 表題
    Title,
    /// 先手
    BlackName,
    /// 後手
    WhiteName,
    /// 下手
    ShitateName,
    /// 上手
    UwateName,
    /// 先手省略名
    BlackShortName,
    /// 後手省略名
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
    /// 先手の持ち時間（CSA V3）
    BlackTimeLimit,
    /// 後手の持ち時間（CSA V3）
    WhiteTimeLimit,
    /// 秒読み
    Byoyomi,
    /// 消費時間
    TimeSpent,
    /// 最大手数（CSA V3）
    MaxMoves,
    /// 持将棋規定（CSA V3）
    Jishogi,
    /// 場所
    Place,
    /// 掲載
    PostedOn,
    /// 備考
    Note,
    /// 記録係
    Scorekeeper,
    /// 作品番号（詰将棋）
    OpusNo,
    /// 作品名（詰将棋）
    OpusName,
    /// 作者（詰将棋）
    Author,
    /// 発表誌（詰将棋）
    PublishedBy,
    /// 発表年月（詰将棋）
    PublishedAt,
    /// 出典（詰将棋）
    Source,
    /// 手数（詰将棋）
    Length,
    /// 完全性（詰将棋）
    Integrity,
    /// 分類（詰将棋）
    Category,
    /// 受賞（詰将棋）
    Award,
}

/// 棋譜の見出し。標準のキーの欄と、利用者が名付けたキーの欄を持つ。
///
/// キーを並べる順は、初めて値を入れた順（JS の `Map` と同じ）。空の値は持たない。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify)
)]
pub struct RecordMetadata {
    standard: Vec<(RecordMetadataKey, String)>,
    // 標準のキーは種類が決まっているので前から探す。利用者のキーは数に上限が無いので、表で引く。
    #[cfg_attr(feature = "tsify", tsify(type = "[string, string][]"))]
    custom: KeyedEntries,
}

impl RecordMetadata {
    /// 空の見出しを作る。
    pub fn new() -> Self {
        Self::default()
    }

    /// 値のある標準のキーを、初めて値を入れた順に返す。
    pub fn standard_metadata_keys(&self) -> impl Iterator<Item = RecordMetadataKey> + '_ {
        self.standard.iter().map(|(key, _)| *key)
    }

    /// 標準のキー `key` の値。無ければ `None`。
    pub fn standard_metadata(&self, key: RecordMetadataKey) -> Option<&str> {
        self.standard
            .iter()
            .find(|(held, _)| *held == key)
            .map(|(_, value)| value.as_str())
    }

    /// 標準のキー `key` の値を `value` にする。`value` が空なら、そのキーを消す。
    ///
    /// 既にあるキーは、並ぶ順を変えずに値だけを替える。
    pub fn set_standard_metadata(&mut self, key: RecordMetadataKey, value: impl Into<String>) {
        set_entry(&mut self.standard, key, value.into());
    }

    /// 値のある利用者のキーを、初めて値を入れた順に返す。
    pub fn custom_metadata_keys(&self) -> impl Iterator<Item = &str> + '_ {
        self.custom.iter().map(|(key, _)| key)
    }

    /// 利用者のキー `key` の値。無ければ `None`。
    pub fn custom_metadata(&self, key: &str) -> Option<&str> {
        self.custom.get(key)
    }

    /// 利用者のキー `key` の値を `value` にする。`value` が空なら、そのキーを消す。
    ///
    /// 既にあるキーは、並ぶ順を変えずに値だけを替える。空のキーも1つのキーとして持つ。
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

/// 先手の対局者名。先手・先手省略名・下手の順に、値のある最初のものを返す。どれも無ければ `None`。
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

/// 後手の対局者名。後手・後手省略名・上手の順に、値のある最初のものを返す。どれも無ければ `None`。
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

/// 先手の対局者名を省略名から探す。先手省略名・先手・下手の順に、値のある最初のものを返す。どれも無ければ `None`。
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

/// 後手の対局者名を省略名から探す。後手省略名・後手・上手の順に、値のある最初のものを返す。どれも無ければ `None`。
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

/// 棋譜のノードを指す値。[`Record::node`] で、そのノードを引く。
///
/// 同じノードは、そのノードを持つどの版でも同じ `NodeId` を持つ。別の棋譜のノードや、分かれた版で後から
/// 足されたノードの `NodeId` は、引いても `None` になる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId {
    index: u32,
    serial: u64,
}

// JS では、中を見せない文字列（`"添字.番号"`）にする。`===` で比べられ、React の key や `Map` の鍵に使える。
// 番号は `u64` で、JS の数では丸まりうる。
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
            // 書き出す文字列と同じ書き方だけを受ける。`"+0.00"` のような別の書き方で引けると、`===` で比べられない。
            .filter(|id| format!("{}.{}", id.index, id.serial) == text)
            .ok_or_else(|| serde::de::Error::custom(format!("not a NodeId: {text:?}")))
    }
}

// tsify の derive が書くものと同じ形。
#[cfg(feature = "tsify")]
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

// ノードを作るたびに増やす番号。添字が同じでも、別の棋譜や分かれた版のノードを見分ける。
static NEXT_SERIAL: AtomicU64 = AtomicU64::new(0);

fn next_serial() -> u64 {
    NEXT_SERIAL.fetch_add(1, Ordering::Relaxed)
}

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

/// 棋譜。開始局面・見出し・指し手の木の組で、変わらない版として使う（`docs/decisions.md` の 1）。
///
/// 複製（`clone`）は手の数によらず安く、複製した版どうしは変えていない部分を共有する。`&mut self` の操作は
/// その値だけを変え、複製した別の版には効かない。今の手と分岐の選択は持たず、版の外の [`RecordCursor`] が持つ。
#[derive(Debug, Clone)]
pub struct Record {
    metadata: Arc<RecordMetadata>,
    initial_position: Arc<Position>,
    root: Arc<NodeData>,
    // ルートより後のノード。添字 i のノードは、ここの i - 1 番目にある。消したノードの枠は `None` にし、詰めない。
    // 詰めると添字が変わり、版の外の `NodeId`（カーソルの今のノードと選択）が別のノードを指す。
    nodes: SharedVec<Option<NodeData>>,
    // 直前に足したノードとその祖先の局面。その子孫に足すときに、ルートから指し直さずに済ませる。
    known_positions: KnownPositions,
}

impl Default for Record {
    /// 平手の開始局面の、手の無い棋譜。
    fn default() -> Self {
        Self::new(Position::new())
    }
}

impl Record {
    /// 開始局面 `initial_position` の、手の無い棋譜を作る。見出しは空。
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

    /// 見出しを `metadata` に替える。
    pub fn set_metadata(&mut self, metadata: RecordMetadata) {
        self.metadata = Arc::new(metadata);
    }

    /// 開始局面。
    pub fn initial_position(&self) -> &Position {
        &self.initial_position
    }

    /// 開始局面のノード。手として特殊な指し手の「開始」を持ち、`first().next()` が1手目。
    pub fn first(&self) -> Node<'_> {
        Node {
            record: self,
            index: 0,
            data: &self.root,
        }
    }

    /// 手を全部消し、見出しを空にする。`initial_position` を渡せば、開始局面もそれに替える。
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

    /// `id` のノード。この版に無ければ `None`。
    pub fn node(&self, id: NodeId) -> Option<Node<'_>> {
        self.node_at(id.index)
            .filter(|node| node.data.serial == id.serial)
    }

    /// `id` のノードを書き換える値。この版に無ければ `None`。
    pub fn node_mut(&mut self, id: NodeId) -> Option<NodeMut<'_>> {
        self.node(id)?;
        Some(NodeMut { record: self, id })
    }

    /// ノード `node` の次の手として `recorded_move` を足し、足したノードを返す。
    ///
    /// 指し手は `node` の局面で `option` に従って指し、
    /// 指せなければ何も変えずに `None` を返す。`node` が特殊な指し手（投了など）なら、その後には続けず、
    /// その前のノードの次に足す。同じ手が既にあれば、足さずにそのノードを返す。`node` がこの版に無いときも `None`。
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

    // `target` の次に手を足すときの親。特殊な指し手の後には続けず、その前のノードの次に足す。
    fn append_parent(target: Node<'_>) -> u32 {
        match (target.data.prev, &target.data.recorded_move) {
            (Some(prev), MoveOrSpecialMove::Special(_)) => prev,
            _ => target.index,
        }
    }

    // ノード `parent` の子に `recorded_move` を足し、足したノードを返す。同じ手の子が既にあれば、足さずにそれを返す。
    // 新しい子は最後の兄弟の後ろに並ぶ。`after` は手を指した後の局面で、王手と次の手番をそこから決める。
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
        // 失敗しうる繋ぎを先に書き、失敗しない `push` を後にする。`None` を返すときは何も変えていない。
        let link = match last_child {
            None => &mut self.data_mut(parent)?.next,
            Some(sibling) => &mut self.data_mut(sibling)?.branch,
        };
        *link = Some(index);
        self.nodes.push(Some(data));
        Some(appended)
    }

    /// しおりを、全部のノードを [`Record::iter`] の順に見て、初めて現れた順に返す。同じしおりは1つにする。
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

    /// 全部のノードを、深さ優先で、次の手を兄弟より先にした順に返す。
    pub fn iter(&self) -> RecordIter<'_> {
        RecordIter {
            record: self,
            next: Some(0),
        }
    }

    fn data(&self, index: u32) -> Option<&NodeData> {
        match index.checked_sub(1) {
            None => Some(&self.root),
            Some(at) => self.nodes.get(at as usize)?.as_ref(),
        }
    }

    fn data_mut(&mut self, index: u32) -> Option<&mut NodeData> {
        match index.checked_sub(1) {
            None => Some(Arc::make_mut(&mut self.root)),
            Some(at) => self.nodes.get_mut(at as usize)?.as_mut(),
        }
    }

    fn node_at(&self, index: u32) -> Option<Node<'_>> {
        Some(Node {
            record: self,
            index,
            data: self.data(index)?,
        })
    }

    // ノード `index` の局面。開始局面から、そこまでの指し手を確認せずに指す（R-RULE-002）。覚えている一番深い祖先から
    // 指し、途中の局面も覚える。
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
            // 次の手が無ければ、自分か祖先の次の兄弟へ進む。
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

/// 版を借りて、棋譜のノードを読む値。
#[derive(Clone, Copy)]
pub struct Node<'a> {
    record: &'a Record,
    index: u32,
    data: &'a NodeData,
}

impl fmt::Debug for Node<'_> {
    // 版の全部を書かないよう、ノードの値だけを書く。
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Node")
            .field("id", &self.id())
            .field("ply", &self.data.ply)
            .field("recorded_move", &self.data.recorded_move)
            .finish_non_exhaustive()
    }
}

impl<'a> Node<'a> {
    /// このノードを指す値。
    pub fn id(&self) -> NodeId {
        NodeId {
            index: self.index,
            serial: self.data.serial,
        }
    }

    /// 前（親）のノード。開始局面のノードは `None`。
    pub fn prev(&self) -> Option<Node<'a>> {
        self.record.node_at(self.data.prev?)
    }

    /// 次の手のうち、最初の分岐のノード。次の手が無ければ `None`。
    pub fn next(&self) -> Option<Node<'a>> {
        self.record.node_at(self.data.next?)
    }

    /// 次の兄弟（同じ手数の、次の分岐）のノード。無ければ `None`。
    pub fn branch(&self) -> Option<Node<'a>> {
        self.record.node_at(self.data.branch?)
    }

    /// コメント。無ければ空の文字列。
    pub fn comment(&self) -> &'a str {
        &self.data.comment
    }

    /// しおり。無ければ空の文字列。
    pub fn bookmark(&self) -> &'a str {
        &self.data.bookmark
    }

    /// 利用者が付けたデータ。付けていなければ `None`。
    pub fn custom_data(&self) -> Option<&'a Value> {
        self.data.custom_data.as_ref()
    }

    /// 手数。開始局面のノードは 0。
    pub fn ply(&self) -> usize {
        self.data.ply
    }

    /// 兄弟の中で何番目の分岐か。最初の分岐は 0。開始局面のノードも 0。
    ///
    /// 前の兄弟を数えるので、兄弟の数に比例する時間がかかる。兄弟は同じ局面から指した違う手で、数はその局面で指せる
    /// 手の種類で頭打ちになる（合法手なら 600 に届かない）。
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

    /// このノードの局面で、次に指す側。特殊な指し手のノードは、前のノードと同じ。
    pub fn next_color(&self) -> Color {
        self.data.next_color
    }

    /// このノードの手。開始局面のノードは特殊な指し手の「開始」。
    pub fn recorded_move(&self) -> &'a MoveOrSpecialMove {
        &self.data.recorded_move
    }

    /// この手を表示する文字列（`☗７六歩`・`☖同　銀`・`投了`）。開始局面のノードは `開始局面`。
    ///
    /// 指し手は、前のノードの局面と手で [`format_move`] に書く（前のノードの手と同じ升なら `同　`）。特殊な指し手は、
    /// 前のノードの手番で [`format_special_move`] に書く。ノードは文字列を持たず、引くたびに開始局面から指し直すので、
    /// 手数に比例する時間がかかる。1本の手順の全部を引くなら [`Record::line_through`] の [`LineRow::display_text`]。
    pub fn display_text(&self) -> String {
        match (self.recorded_move(), self.prev()) {
            (MoveOrSpecialMove::Move(_), Some(prev)) => self.display_text_after(&prev.position()),
            _ => self.display_text_after(&self.record.initial_position),
        }
    }

    // 前のノードの局面 `before` から、この手を表示する文字列を作る。特殊な指し手は `before` を見ない。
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

    /// 消費時間を表示する文字列。この手の消費時間の `M:SS` と、この手を指した側の合計の `HH:MM:SS` を ` / ` で繋ぐ。
    ///
    /// 合計は [`Node::total_elapsed_ms`] で、手数に比例する時間がかかる。多くのノードで引くなら [`ElapsedTotals`]。
    pub fn time_text(&self) -> String {
        ElapsedTotals::new(self.record).time_text(*self)
    }

    /// この手で相手の玉に王手がかかっていれば真。特殊な指し手と開始局面のノードは偽。
    pub fn is_check(&self) -> bool {
        self.data.is_check
    }

    /// 兄弟が2つ以上あれば真。開始局面のノードは偽。
    pub fn has_branch(&self) -> bool {
        self.prev()
            .and_then(|parent| parent.next())
            .and_then(|first| first.branch())
            .is_some()
    }

    /// 兄弟の最初（本譜の側）なら真。開始局面のノードも真。
    pub fn is_first_branch(&self) -> bool {
        match self.prev() {
            None => true,
            Some(parent) => parent.data.next == Some(self.index),
        }
    }

    /// 次の手に指し手が無ければ真。次の手が特殊な指し手だけのときも真。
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

    /// この手を指した側の、この手までの消費時間の合計（ミリ秒）。自分の時間と、2つ前のノードの合計を足す。
    ///
    /// 引くたびに開始局面まで遡るので、手数に比例する時間がかかる。多くのノードで引くなら [`ElapsedTotals`]。
    pub fn total_elapsed_ms(&self) -> f64 {
        ElapsedTotals::new(self.record).total_elapsed_ms(*self)
    }
}

/// 版を可変で借りて、棋譜のノードを書き換える値。
///
/// 書き換えは、この版だけに効く。複製した別の版は変わらない。
#[derive(Debug)]
pub struct NodeMut<'a> {
    record: &'a mut Record,
    id: NodeId,
}

impl NodeMut<'_> {
    /// このノードを指す値。
    pub fn id(&self) -> NodeId {
        self.id
    }

    /// コメントを `comment` にする。
    pub fn set_comment(&mut self, comment: impl Into<String>) {
        if let Some(data) = self.record.data_mut(self.id.index) {
            data.comment = comment.into();
        }
    }

    /// コメントの後ろに行 `line` を足す（[`push_line`]）。
    pub(crate) fn push_comment_line(&mut self, line: &str) {
        if let Some(data) = self.record.data_mut(self.id.index) {
            push_line(&mut data.comment, line);
        }
    }

    /// しおりを `bookmark` にする。空の文字列で消す。
    pub fn set_bookmark(&mut self, bookmark: impl Into<String>) {
        if let Some(data) = self.record.data_mut(self.id.index) {
            data.bookmark = bookmark.into();
        }
    }

    /// 利用者のデータを `custom_data` にする。`None` で消す。
    pub fn set_custom_data(&mut self, custom_data: Option<Value>) {
        if let Some(data) = self.record.data_mut(self.id.index) {
            data.custom_data = custom_data;
        }
    }

    /// 消費時間を `elapsed_ms`（ミリ秒）にする。子孫の合計も、読むときにこの値から求まる。
    pub fn set_elapsed_ms(&mut self, elapsed_ms: f64) {
        if let Some(data) = self.record.data_mut(self.id.index) {
            data.elapsed_ms = elapsed_ms;
        }
    }
}

/// 形式の文字列から読んだ棋譜と、読み手が読み飛ばした行。KIF・KI2（[`crate::import_kif`]・[`crate::import_ki2`]）・CSA・USI（[`import_usi`]）の読み手が返す。
///
/// 読み飛ばした行は、途中から壊れた棋譜を見分けるのに使う（要件 3）。
#[derive(Debug, Clone)]
pub struct ImportedRecord {
    /// 読んだ棋譜。
    pub record: Record,
    /// 読み飛ばした行。入力の順に並ぶ。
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

    // 玉を行き来させる手を `count` 手続けた、分岐の無い棋譜。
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
        // 変えていない部分は共有したまま。写したのは、書いたノードのある葉と、足した葉だけ。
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
        // 後手の手を、先手の番の開始局面に足す。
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

    // しおりは利用者が付ける文字列なので、JS のオブジェクトの名前と同じ名前でも落とさない。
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

    // 足した手を順に返す。手は、足す前の局面で USI から作る。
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

    // 駒落ちは上手（後手）から指すので、1手目に後手の記号を付ける（R-RULE-006）。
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

    // 表示の文字列はノードの前の手から作る。投了の後に足した ２二銀 は、投了の分岐で、前のノード（▲２二角成）と
    // 同じ升へ動くので `☖同　銀` になる。足した順によらず、KIF に書いて読み直した棋譜と同じ文字列になる。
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
