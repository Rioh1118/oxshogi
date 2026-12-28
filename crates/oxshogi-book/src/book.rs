//! 形式によらない定跡の値。

use std::collections::HashMap;

use crate::key::BookKey;

/// 候補手。
///
/// 指し手以外の欄は、形式によっては持たない。同じ形式でも、行によって欠けることがある。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookMove {
    /// USI の指し手（`7g7f`、`8h2b+`、`P*5e`）。その局面で指せるとは限らない。
    pub usi_move: String,
    /// 相手の応手。USI の指し手で表す。
    pub ponder: Option<String>,
    /// 手番の側から見た評価値。
    pub value: Option<i32>,
    /// 探索の深さ。
    pub depth: Option<i32>,
    /// この手が選ばれた回数。
    pub count: Option<u64>,
}

impl BookMove {
    /// 指し手だけを持つ候補手を作る。
    pub fn new(usi_move: impl Into<String>) -> Self {
        Self {
            usi_move: usi_move.into(),
            ponder: None,
            value: None,
            depth: None,
            count: None,
        }
    }
}

/// 1局面分の候補手。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BookEntry {
    /// 局面の手数。定跡になければ `None`。同じ局面が手数違いで2回書かれていれば、先に書かれた手数。
    pub ply: Option<u32>,
    /// 候補手。定跡に書かれた順に並び、先頭がその局面の最善手。候補手のない局面では空。
    pub moves: Vec<BookMove>,
}

/// メモリに展開した定跡。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Book {
    pub(crate) entries: HashMap<BookKey, BookEntry>,
}

impl Book {
    /// 空の定跡を作る。
    pub fn new() -> Self {
        Self::default()
    }

    /// 局面の数を返す。同じ局面は1つに数えるため、テキスト定跡の `# NOE:` の値とは異なることがある。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 局面がなければ真を返す。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 局面の項目を返す。定跡になければ `None` を返す。
    pub fn get(&self, key: &BookKey) -> Option<&BookEntry> {
        self.entries.get(key)
    }

    /// 局面の項目を設定する。前の項目があれば、置き換えて返す。
    pub fn insert(&mut self, key: BookKey, entry: BookEntry) -> Option<BookEntry> {
        self.entries.insert(key, entry)
    }

    /// 局面の項目を取り除いて返す。定跡になければ `None` を返す。
    pub fn remove(&mut self, key: &BookKey) -> Option<BookEntry> {
        self.entries.remove(key)
    }

    /// 全部の局面と項目を返す。順序は決まっていない。
    pub fn iter(&self) -> impl Iterator<Item = (&BookKey, &BookEntry)> {
        self.entries.iter()
    }

    /// 全部の局面と項目を、定跡の鍵のバイト列の昇順に返す。やねうら王の `BookOnTheFly` で引ける順序と同じ。
    pub fn iter_sorted(&self) -> impl Iterator<Item = (&BookKey, &BookEntry)> {
        let mut sorted: Vec<_> = self.entries.iter().collect();
        sorted.sort_unstable_by(|a, b| a.0.as_str().as_bytes().cmp(b.0.as_str().as_bytes()));
        sorted.into_iter()
    }
}
