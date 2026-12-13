//! 形式によらない定跡の値。局面の鍵ごとに、手数と候補手の並びを持つ。

use std::collections::HashMap;

use crate::key::BookKey;

/// 定跡が持つ1手ぶんの情報。
///
/// 評価値・深さ・回数は、形式によっては無く、同じ形式でも行ごとに欠ける。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookMove {
    /// USI の指し手の文字列（`7g7f`・`8h2b+`・`P*5e`）。
    ///
    /// 読み手は形（短い ASCII の英数字と `*`・`+`）だけを見る。その局面で指せるかは見ないので、盤に当てる側が見る。
    pub usi_move: String,
    /// 相手の応手（USI の指し手の文字列）。定跡に `none` と書かれていれば `None`。
    pub ponder: Option<String>,
    /// 手番の側から見た評価値。
    pub value: Option<i32>,
    /// この手を決めたときの探索の深さ。
    pub depth: Option<i32>,
    /// この手が選ばれた回数。
    pub count: Option<u64>,
}

impl BookMove {
    /// 指し手 `usi_move` だけを持ち、ほかの欄を持たない候補手を作る。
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

/// 定跡の1局面ぶん。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BookEntry {
    /// 局面の手数。定跡に書かれていなければ `None`。同じ局面が手数違いで2度書かれていたら、先に読んだ方。
    pub ply: Option<u32>,
    /// 候補手。定跡に書かれた順で、先頭がその局面の最善手。指し手が1つも書かれていない局面は空。
    pub moves: Vec<BookMove>,
}

/// メモリに展開した定跡。
///
/// 読み手（[`crate::read_yaneuraou_db`]）が作り、書き手（[`crate::write_yaneuraou_db`]）が書く。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Book {
    pub(crate) entries: HashMap<BookKey, BookEntry>,
}

impl Book {
    /// 空の定跡を作る。
    pub fn new() -> Self {
        Self::default()
    }

    /// 局面の数。指し手の数ではない。正規化して同じ局面をまとめた後の数で、ファイルの `# NOE:` の値ではない。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 局面が1つも無ければ真を返す。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 局面 `key` の項目。定跡に無ければ `None`。
    pub fn get(&self, key: &BookKey) -> Option<&BookEntry> {
        self.entries.get(key)
    }

    /// 局面 `key` の項目を `entry` にする。前の項目があれば返し、無ければ `None`。
    pub fn insert(&mut self, key: BookKey, entry: BookEntry) -> Option<BookEntry> {
        self.entries.insert(key, entry)
    }

    /// 局面 `key` の項目を消して返す。載っていなければ `None`。
    pub fn remove(&mut self, key: &BookKey) -> Option<BookEntry> {
        self.entries.remove(key)
    }

    /// 局面と項目の組を、決まらない順に返す。
    pub fn iter(&self) -> impl Iterator<Item = (&BookKey, &BookEntry)> {
        self.entries.iter()
    }

    /// 局面と項目の組を、鍵の文字列のバイトの昇順に返す。テキスト定跡を書く順で、やねうら王の `BookOnTheFly` が引ける順。
    pub fn iter_sorted(&self) -> impl Iterator<Item = (&BookKey, &BookEntry)> {
        let mut sorted: Vec<_> = self.entries.iter().collect();
        sorted.sort_unstable_by(|a, b| a.0.as_str().as_bytes().cmp(b.0.as_str().as_bytes()));
        sorted.into_iter()
    }
}
