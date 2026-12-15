//! どの層からも使う道具。時間の表示（[`time`]）と、crate の中だけで使う文字列の道具と、キーで引ける組（`keyed_entries`）を置く。文字列の道具のうち、書き手の改行（[`ReturnCode`]）だけは公開する。

pub(crate) mod keyed_entries;
pub(crate) mod string;
pub(crate) mod time;

pub use string::ReturnCode;
