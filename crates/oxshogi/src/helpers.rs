//! どの層からも使う道具。tsshogi の `helpers` と同じく、時間の表示（[`time`]）と、crate の中だけで使う文字列の道具を置く。文字列の道具のうち、書き手の改行（[`ReturnCode`]）だけは公開する。

pub(crate) mod string;
pub mod time;

pub use string::ReturnCode;
