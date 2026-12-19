//! `.sbk` を読んでメモリに展開する。

use std::collections::VecDeque;
use std::io::Read;

use oxshogi::{DoMoveOption, Position};

use super::move32::usi_of_sbk_move;
use super::wire::{Field, Fields, Value};
use super::{
    BOOK_STATES, MOVE_MOVE, MOVE_NEXT_STATE_ID, MOVE_WEIGHT, NO_NEXT_STATE, STATE_ID, STATE_MOVES,
    STATE_POSITION,
};
use crate::book::{Book, BookEntry, BookMove};
use crate::error::{BookError, InvalidSbkError};
use crate::key::{parse_position, BookKey};
use crate::yaneuraou_db::fits_expanded;

/// 読んだ `.sbk` と、読みながらの記録。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ExpandedSbk {
    /// 読んだ定跡。
    pub book: Book,
    /// 局面を決められずに捨てた局面（`SBookState`）の数。SFEN が無く、SFEN のある局面から指して着けないもの
    /// （指せない手を通らないと着けないものを含む）。0 でなければ、定跡の一部が欠けている。
    pub unplaced_states: u64,
}

/// 読んだ局面1つ。
pub(super) struct State {
    pub(super) position: Option<String>,
    pub(super) moves: Vec<SbkMove>,
}

pub(super) struct SbkMove {
    usi_move: String,
    weight: i32,
    pub(super) next: Option<usize>,
}

/// ShogiGUI の定跡（`.sbk`）を、渡された読み手から全部読んでメモリに展開する。
///
/// 局面の SFEN（`Position`）がある局面と、先頭の SFEN の無い局面（平手とみなす）から、指し手で辿って SFEN の無い局面を
/// 決める。指し手は合法かを見て指す。同じ局面を表す局面が2つあれば、並びの先の方を残す。
///
/// 局面と指し手の数から展開した後の大きさを見積もり、`max_expanded_bytes`（バイト）を超えたら読むのを止める。見積もり方は
/// テキスト定跡と同じで、既定の上限は [`crate::DEFAULT_MAX_EXPANDED_BYTES`]。読む前のファイルの大きさの上限は呼び出し側が
/// 当てる。
///
/// 候補手は指し手と回数（`Weight`。0 以下なら `None`）だけを持ち、評価値・深さ・応手は持たない。項目の手数は `None`。
/// `Book` に欄の無いもの（局面のコメント・勝敗の数・評価値の記録、指し手の評価）は読まない。指し手の無い局面（ShogiGUI が
/// 定跡の末端に書く局面）は、候補手の無い項目になる。
///
/// # Errors
///
/// Protocol Buffers として読めない（途中で切れている、知らない符号化、文字列が UTF-8 でない）、局面の `Id` が並びの添字と
/// 違う、`NextStateId` が並びの外を指す、指し手の 32 ビットが指し手として読めない、局面の SFEN を鍵にできないときは
/// [`BookError::InvalidSbk`]。見積もりが上限を超えたら [`BookError::TooLarge`]。読み手の失敗は [`BookError::Io`]。
pub fn read_shogigui_sbk<R: Read>(
    mut reader: R,
    max_expanded_bytes: u64,
) -> Result<ExpandedSbk, BookError> {
    let states = {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes)?;
        read_states(&bytes, max_expanded_bytes)?
    };
    let positions = place_states(&states)?;

    let mut book = Book::new();
    let mut unplaced_states = 0;
    for (state, position) in states.into_iter().zip(positions) {
        let Some(position) = position else {
            unplaced_states += 1;
            continue;
        };
        let key = BookKey::from_position(&position)?;
        let moves = state
            .moves
            .into_iter()
            .map(|sbk_move| BookMove {
                count: u64::try_from(sbk_move.weight)
                    .ok()
                    .filter(|weight| *weight > 0),
                ..BookMove::new(sbk_move.usi_move)
            })
            .collect();
        book.entries
            .entry(key)
            .or_insert(BookEntry { ply: None, moves });
    }
    Ok(ExpandedSbk {
        book,
        unplaced_states,
    })
}

fn malformed(offset: u64) -> BookError {
    InvalidSbkError::Malformed { offset }.into()
}

fn bytes_of<'a>(field: &Field<'a>) -> Result<&'a [u8], BookError> {
    match field.value {
        Value::Bytes(bytes) => Ok(bytes),
        _ => Err(malformed(field.offset)),
    }
}

fn int32_of(field: &Field<'_>) -> Result<i32, BookError> {
    field.int32().ok_or_else(|| malformed(field.offset))
}

/// 読んだ局面と指し手の数。展開した後の大きさの見積もりに当てる。
struct Budget {
    max_expanded_bytes: u64,
    states: u64,
    moves: u64,
    /// 今読んでいる局面が始まる位置。
    state_offset: u64,
}

impl Budget {
    fn count_state(&mut self, offset: u64) -> Result<(), BookError> {
        self.state_offset = offset;
        self.states += 1;
        self.check()
    }

    fn count_move(&mut self) -> Result<(), BookError> {
        self.moves += 1;
        self.check()
    }

    fn check(&self) -> Result<(), BookError> {
        if fits_expanded(self.max_expanded_bytes, self.states, self.moves) {
            Ok(())
        } else {
            Err(BookError::TooLarge {
                read_bytes: self.state_offset,
            })
        }
    }
}

pub(super) fn read_states(bytes: &[u8], max_expanded_bytes: u64) -> Result<Vec<State>, BookError> {
    let mut states = Vec::new();
    let mut budget = Budget {
        max_expanded_bytes,
        states: 0,
        moves: 0,
        state_offset: 0,
    };
    for field in Fields::new(bytes, 0) {
        let field = field.map_err(malformed)?;
        if field.number != BOOK_STATES {
            continue;
        }
        budget.count_state(field.offset)?;
        let index = states.len();
        states.push(read_state(
            bytes_of(&field)?,
            field.value_offset,
            index,
            &mut budget,
        )?);
    }
    let count = states.len();
    for (index, state) in states.iter().enumerate() {
        if state
            .moves
            .iter()
            .any(|m| m.next.is_some_and(|next| next >= count))
        {
            return Err(InvalidSbkError::NextStateOutOfRange {
                state: index as u64,
            }
            .into());
        }
    }
    Ok(states)
}

fn read_state(
    bytes: &[u8],
    base: u64,
    index: usize,
    budget: &mut Budget,
) -> Result<State, BookError> {
    let mut id = 0;
    let mut position = None;
    let mut moves = Vec::new();
    for field in Fields::new(bytes, base) {
        let field = field.map_err(malformed)?;
        match field.number {
            STATE_ID => id = int32_of(&field)?,
            STATE_POSITION => {
                let text =
                    std::str::from_utf8(bytes_of(&field)?).map_err(|_| malformed(field.offset))?;
                position = (!text.is_empty()).then(|| text.to_owned());
            }
            STATE_MOVES => {
                budget.count_move()?;
                moves.push(read_move(bytes_of(&field)?, field.value_offset, index)?);
            }
            _ => {}
        }
    }
    if usize::try_from(id).ok() != Some(index) {
        return Err(InvalidSbkError::IdMismatch {
            state: index as u64,
        }
        .into());
    }
    Ok(State { position, moves })
}

fn read_move(bytes: &[u8], base: u64, state: usize) -> Result<SbkMove, BookError> {
    let (mut raw, mut weight, mut next) = (0, 0, NO_NEXT_STATE);
    for field in Fields::new(bytes, base) {
        let field = field.map_err(malformed)?;
        match field.number {
            MOVE_MOVE => raw = int32_of(&field)? as u32,
            MOVE_WEIGHT => weight = int32_of(&field)?,
            MOVE_NEXT_STATE_ID => next = int32_of(&field)?,
            _ => {}
        }
    }
    let usi_move = usi_of_sbk_move(raw).ok_or(InvalidSbkError::InvalidMove {
        state: state as u64,
        raw,
    })?;
    let next = match next {
        NO_NEXT_STATE => None,
        next => Some(
            usize::try_from(next).map_err(|_| InvalidSbkError::NextStateOutOfRange {
                state: state as u64,
            })?,
        ),
    };
    Ok(SbkMove {
        usi_move,
        weight,
        next,
    })
}

/// 局面ごとの局面（盤・手番・持ち駒）を決める。決められない局面は `None`。
pub(super) fn place_states(states: &[State]) -> Result<Vec<Option<Position>>, BookError> {
    let mut positions: Vec<Option<Position>> = Vec::with_capacity(states.len());
    let mut queue = VecDeque::new();
    for (index, state) in states.iter().enumerate() {
        let position = match &state.position {
            Some(sfen) => {
                let (key, _) =
                    parse_position(sfen).map_err(|reason| InvalidSbkError::InvalidPosition {
                        state: index as u64,
                        reason,
                    })?;
                Some(
                    key.to_position()
                        .map_err(|reason| InvalidSbkError::InvalidPosition {
                            state: index as u64,
                            reason,
                        })?,
                )
            }
            // 先頭の局面だけは、平手なら SFEN を省ける（記事「ShogiGUI の定跡データ形式 (SBK)」の「Position」）。
            None if index == 0 => Some(Position::new()),
            None => None,
        };
        if position.is_some() {
            queue.push_back(index);
        }
        positions.push(position);
    }
    while let Some(index) = queue.pop_front() {
        let Some(Some(parent)) = positions.get(index).cloned() else {
            continue;
        };
        let Some(state) = states.get(index) else {
            continue;
        };
        for sbk_move in &state.moves {
            let Some(next) = sbk_move.next else {
                continue;
            };
            if !matches!(positions.get(next), Some(None)) {
                continue;
            }
            let Some(child) = played(&parent, &sbk_move.usi_move) else {
                continue;
            };
            if let Some(slot) = positions.get_mut(next) {
                *slot = Some(child);
                queue.push_back(next);
            }
        }
    }
    Ok(positions)
}

/// 局面 `position` で `usi_move` を合法かを見て指した後の局面。指せなければ `None`。
fn played(position: &Position, usi_move: &str) -> Option<Position> {
    let mut next = position.clone();
    let played = next.create_move_by_usi(usi_move)?;
    next.do_move(played, DoMoveOption::default())
        .then_some(next)
}
