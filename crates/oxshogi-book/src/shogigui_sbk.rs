//! ShogiGUI の定跡（`.sbk`）を読み書きする。
//!
//! `.sbk` の仕様は公開されていない。次の資料から書いた。ShogiGUI と BookConv の C# のソース（ライセンスの表示がない）は
//! 読んでいない。
//!
//! - メッセージと欄の番号、指し手の 32 ビットの説明: BookConv（`ai5/BookConv`、版 `2c50aa62`）の `BookConv/Book/book.proto`。
//!   作者がこのファイルに CC0 を表示している
//! - 局面の番号と並びの添字、局面の SFEN を省ける局面、局面のハッシュ（`BoardKey`・`HandKey`）を 0 にしてよいこと、次の
//!   局面がない手の `NextStateId` が -1 であること: sunfish-shogi「ShogiGUI の定跡データ形式 (SBK)」（Qiita、2026-06-07）
//! - 駒の番号（歩1 香2 桂3 銀4 金5 角6 飛7 玉8、成った駒は 8 を足す、後手は 0x10 を足す）: ShogiHome（MIT、版 `0265a81b`）の
//!   `src/background/book/sbk_move.ts`
//! - 符号化: Protocol Buffers の文書「Encoding」（varint、長さ付きの欄、負の int32 を 10 バイトの varint で書くこと）
//!
//! ファイルの並び（ヘッダはなく、`SBook` のメッセージ1つ。欄の番号を `=` の右に書く）:
//!
//! ```text
//! SBook      Author = 1（文字列）、Description = 2（文字列）、BookStates = 3（SBookState の並び）
//! SBookState Id = 1（並びの添字と同じ）、BoardKey = 2、HandKey = 3、Games = 4、WonBlack = 5、WonWhite = 6、
//!            Position = 7（SFEN。省けば親の局面から指して求める）、Comment = 8、Moves = 9、Evals = 10
//! SBookMove  Move = 1（int32）、Evaluation = 2、Weight = 3、NextStateId = 4（指した先の局面の Id。無ければ -1）
//! ```
//!
//! 指し手の 32 ビット: 0〜3 が移動元の段、4〜7 が移動元の筋（打つ手はどちらも 0）、8〜11 が移動先の段、12〜15 が移動先の筋、
//! 19 が成り、20〜23 が取った駒の番号、24〜28 が動かした駒（打つ手は打った駒）の番号、31 が後手の手。
//!
//! 読み書きするのは、[`crate::Book`] で表せる欄（局面、指し手、回数）だけ。

mod move32;
mod read;
mod wire;
mod write;

pub use read::{read_shogigui_sbk, ExpandedSbk};
pub use write::write_shogigui_sbk;

/// `SBook` の欄の番号。
const BOOK_STATES: u32 = 3;
const BOOK_AUTHOR: u32 = 1;
const BOOK_DESCRIPTION: u32 = 2;

/// `SBookState` の欄の番号。
const STATE_ID: u32 = 1;
const STATE_BOARD_KEY: u32 = 2;
const STATE_HAND_KEY: u32 = 3;
const STATE_GAMES: u32 = 4;
const STATE_WON_BLACK: u32 = 5;
const STATE_WON_WHITE: u32 = 6;
const STATE_POSITION: u32 = 7;
const STATE_MOVES: u32 = 9;

/// `SBookMove` の欄の番号。
const MOVE_MOVE: u32 = 1;
const MOVE_EVALUATION: u32 = 2;
const MOVE_WEIGHT: u32 = 3;
const MOVE_NEXT_STATE_ID: u32 = 4;

/// 指した先の局面が定跡にないことを表す `NextStateId`。
const NO_NEXT_STATE: i32 = -1;

#[cfg(test)]
mod tests;
