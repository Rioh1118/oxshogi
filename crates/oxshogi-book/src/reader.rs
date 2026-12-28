//! 定跡の形式によらずに局面を引く trait。

use std::io::{BufRead, Read, Seek};

use crate::apery_bin::AperyBin;
use crate::book::{Book, BookEntry};
use crate::error::BookError;
use crate::key::BookKey;
use crate::yaneuraou_db::SortedYaneuraouDb;
use crate::yaneuraou_ybb::YaneuraouYbb;

/// 局面の項目を引ける定跡。
///
/// 実装は次のことを守る。
///
/// - `None` は、局面が定跡にないことだけを表す。読めなかった場合はエラーを返す
/// - 候補手を、定跡に書かれた順に返す。先頭がその局面の最善手になる
/// - 定跡が壊れていても panic しない
pub trait BookReader {
    /// 局面の項目を返す。定跡になければ `None` を返す。
    ///
    /// # Errors
    ///
    /// 定跡を読めない場合と、定跡が壊れている場合に返す。詳しい条件は、実装する型の `find` にある。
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
