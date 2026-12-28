//! ShogiGUI の定跡の書き出し。

use std::collections::HashMap;
use std::io::Write;

use oxshogi::{DoMoveOption, Position};

use super::move32::sbk_move_of;
use super::wire::Message;
use super::{
    BOOK_AUTHOR, BOOK_DESCRIPTION, BOOK_STATES, MOVE_EVALUATION, MOVE_MOVE, MOVE_NEXT_STATE_ID,
    MOVE_WEIGHT, NO_NEXT_STATE, STATE_BOARD_KEY, STATE_GAMES, STATE_HAND_KEY, STATE_ID,
    STATE_MOVES, STATE_POSITION, STATE_WON_BLACK, STATE_WON_WHITE,
};
use crate::book::{Book, BookEntry};
use crate::error::{excerpt, BookError, UnwritableError};
use crate::key::BookKey;

/// 定跡を ShogiGUI の形式（`.sbk`）で書く。
///
/// 局面は、鍵のバイト列の昇順に並べる。全部の局面に SFEN を書き、手数がなければ 1 とする。`BoardKey` と `HandKey` は 0 にする
/// （ShogiGUI は SFEN から計算し直す）。
///
/// 候補手は、指し手と回数だけを書く。応手、評価値、深さは、形式に欄がないため失われる。回数がなければ 0 と書く。
/// 0 は読み戻すと `None` になる。著者、説明、勝敗の数、指し手の評価は、空か 0 にする。
///
/// 合法手かどうかは検査しない。指せない手と、指した先の局面が定跡にない手の `NextStateId` は -1 にする。
///
/// # Errors
///
/// `writer` の失敗以外は、書き始める前に返す。
///
/// - 移動元に駒がないか、書いても同じ指し手に読み戻せない: [`UnwritableError::Move`]
/// - 回数、手数、局面の数のどれかが `i32` に収まらない: [`UnwritableError::OutOfRange`]
/// - 鍵を局面にできない: [`BookError::InvalidKey`]
/// - `writer` が失敗した: [`BookError::Io`]
pub fn write_shogigui_sbk<W: Write>(mut writer: W, book: &Book) -> Result<(), BookError> {
    let entries: Vec<(&BookKey, &BookEntry)> = book.iter_sorted().collect();
    if i32::try_from(entries.len()).is_err() {
        return Err(UnwritableError::OutOfRange("state count").into());
    }
    let ids: HashMap<&BookKey, i32> = entries
        .iter()
        .enumerate()
        .map(|(id, (key, _))| (*key, id as i32))
        .collect();

    let mut sbook = Message::default();
    sbook.bytes(BOOK_AUTHOR, b"");
    sbook.bytes(BOOK_DESCRIPTION, b"");
    for (id, (key, entry)) in entries.iter().enumerate() {
        let state = state_message(id as i32, key, entry, &ids)?;
        sbook.bytes(BOOK_STATES, &state);
    }
    writer.write_all(&sbook.into_bytes())?;
    Ok(())
}

fn state_message(
    id: i32,
    key: &BookKey,
    entry: &BookEntry,
    ids: &HashMap<&BookKey, i32>,
) -> Result<Vec<u8>, BookError> {
    let position = key.to_position()?;
    let ply = match entry.ply {
        Some(ply) => i32::try_from(ply).map_err(|_| UnwritableError::OutOfRange("ply"))?,
        None => 1,
    };
    let mut state = Message::default();
    state.int32(STATE_ID, id);
    state.uint(STATE_BOARD_KEY, 0);
    state.uint(STATE_HAND_KEY, 0);
    state.int32(STATE_GAMES, 0);
    state.int32(STATE_WON_BLACK, 0);
    state.int32(STATE_WON_WHITE, 0);
    state.bytes(STATE_POSITION, position.sfen_with_next_ply(ply).as_bytes());
    for book_move in &entry.moves {
        let unwritable = || UnwritableError::Move(excerpt(&book_move.usi_move));
        let raw = sbk_move_of(&position, &book_move.usi_move).ok_or_else(unwritable)?;
        let weight = match book_move.count {
            Some(count) => {
                i32::try_from(count).map_err(|_| UnwritableError::OutOfRange("count"))?
            }
            None => 0,
        };
        let next = next_key(&position, &book_move.usi_move)
            .and_then(|next| ids.get(&next).copied())
            .unwrap_or(NO_NEXT_STATE);
        let mut sbk_move = Message::default();
        sbk_move.int32(MOVE_MOVE, raw as i32);
        sbk_move.int32(MOVE_EVALUATION, 0);
        sbk_move.int32(MOVE_WEIGHT, weight);
        sbk_move.int32(MOVE_NEXT_STATE_ID, next);
        state.bytes(STATE_MOVES, &sbk_move.into_bytes());
    }
    Ok(state.into_bytes())
}

/// 指した後の局面の鍵を返す。合法手でなければ `None` を返す。
fn next_key(position: &Position, usi_move: &str) -> Option<BookKey> {
    let mut next = position.clone();
    let played = next.create_move_by_usi(usi_move)?;
    next.do_move(played, DoMoveOption::default())
        .then(|| BookKey::from_position(&next).ok())
        .flatten()
}
