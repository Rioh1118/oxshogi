//! 定跡を `.sbk` に書く。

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

/// 定跡 `book` を、ShogiGUI の定跡（`.sbk`）として `writer` に書く。
///
/// 局面は鍵の文字列のバイトの昇順に並べ、並びの添字を `Id` にする。どの局面にも SFEN（`Position`）を書く（記事
/// 「ShogiGUI の定跡データ形式 (SBK)」は、省ける局面に書いてもよいとする。千日手の輪で SFEN を辿れなくなることも無い）。
/// 手数の無い局面の SFEN は手数 1 と書く。局面のハッシュ（`BoardKey`・`HandKey`）は 0 と書く（ShogiGUI は SFEN から
/// 求め直す）。指した先が定跡にある手は、その局面の `Id` を `NextStateId` に書き、無ければ -1。
///
/// 候補手が合法かは見ない（ほかの形式の書き手と同じ）。指せない手の `NextStateId` は -1。
///
/// 候補手の回数を `Weight` に書き、回数の無い候補手は 0 と書く。形式に欄の無い評価値・深さ・応手は書かない。読み手は
/// 0 の `Weight` を回数無しと読むので、回数 0 の候補手は、読み戻すと回数無しになる。著者・説明・勝敗の数・指し手の評価は
/// 空か 0 と書く。
///
/// # Errors
///
/// 候補手がその局面で作れない（元に駒が無い）か、書いても読み戻して同じ文字列にならないときは
/// [`UnwritableError::Move`]。回数か手数が int32 に、局面の数が int32 の `Id` に収まらないときは
/// [`UnwritableError::OutOfRange`]。どれも書き始める前に返す。鍵を局面にできないときは [`BookError::InvalidKey`]。
/// 書き手の失敗は [`BookError::Io`]。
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

/// 局面 `position` で `usi_move` を合法かを見て指した先の鍵。指せなければ `None`。
fn next_key(position: &Position, usi_move: &str) -> Option<BookKey> {
    let mut next = position.clone();
    let played = next.create_move_by_usi(usi_move)?;
    next.do_move(played, DoMoveOption::default())
        .then(|| BookKey::from_position(&next).ok())
        .flatten()
}
