//! 形式によらず、局面から定跡の項目を引く。

use std::io::{BufRead, Read, Seek};

use crate::apery_bin::AperyBin;
use crate::book::{Book, BookEntry};
use crate::error::BookError;
use crate::key::BookKey;
use crate::yaneuraou_db::SortedYaneuraouDb;
use crate::yaneuraou_ybb::YaneuraouYbb;

/// 局面から定跡の項目を引くもの。展開した [`Book`]、並んだテキスト定跡 [`SortedYaneuraouDb`]、`.ybb` の
/// [`YaneuraouYbb`]、Apery の `.bin` の [`AperyBin`] が実装する。形式の差（メモリに展開するか、引くたびに読むか）は
/// この裏に閉じる。
///
/// 実装が守ること:
///
/// - 読めなかったことを `None` に丸めない。`None` は「載っていない」だけを意味する
/// - 候補手は定跡に書かれた順に返す。先頭がその局面の最善手
/// - 壊れた内容で panic しない
pub trait BookReader {
    /// 局面の項目を引く。載っていなければ `None`。
    ///
    /// # Errors
    ///
    /// 読み手の失敗と、定跡が壊れているときの理由。どれを返すかは実装ごとの `find` の説明にある。
    fn find(&mut self, key: &BookKey) -> Result<Option<BookEntry>, BookError>;
}

impl BookReader for Book {
    fn find(&mut self, key: &BookKey) -> Result<Option<BookEntry>, BookError> {
        Ok(self.get(key).cloned())
    }
}

impl<R: BufRead + Seek> BookReader for SortedYaneuraouDb<R> {
    fn find(&mut self, key: &BookKey) -> Result<Option<BookEntry>, BookError> {
        SortedYaneuraouDb::find(self, key)
    }
}

impl<R: Read + Seek> BookReader for YaneuraouYbb<R> {
    fn find(&mut self, key: &BookKey) -> Result<Option<BookEntry>, BookError> {
        YaneuraouYbb::find(self, key)
    }
}

impl<R: Read + Seek> BookReader for AperyBin<R> {
    fn find(&mut self, key: &BookKey) -> Result<Option<BookEntry>, BookError> {
        AperyBin::find(self, key)
    }
}

impl<T: BookReader + ?Sized> BookReader for &mut T {
    fn find(&mut self, key: &BookKey) -> Result<Option<BookEntry>, BookError> {
        (**self).find(key)
    }
}

impl<T: BookReader + ?Sized> BookReader for Box<T> {
    fn find(&mut self, key: &BookKey) -> Result<Option<BookEntry>, BookError> {
        (**self).find(key)
    }
}
