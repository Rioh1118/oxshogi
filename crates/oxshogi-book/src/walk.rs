//! 候補手から先の線の長さ。

use oxshogi::{DoMoveOption, MoveFrom, Position, HAND_PIECE_TYPES};

use crate::error::BookError;
use crate::key::BookKey;
use crate::reader::BookReader;

/// 1本の線を進める手数の上限。
///
/// 鍵は手数を区別しないため、同じ局面に戻る線は終わらない。実際の定跡の線がこの手数に達することは少ない。値は obs-shogi と同じ。
pub const MAX_WALK_PLIES: u32 = 64;

/// 候補手1つから、定跡の先頭の手を続けて指した線。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookLine {
    /// 最初に指した手。[`walk()`] に渡した文字列のまま。
    pub usi_move: String,
    /// 指せた手数。最初の手を含む。最初の手を指せなければ 0、指した後の局面が定跡になければ 1。
    pub plies: u32,
    /// 止まった理由。
    pub stopped: BookWalkStop,
}

/// 線が止まった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum BookWalkStop {
    /// 次の局面が定跡にないか、候補手を持たない。
    OutOfBook,
    /// [`MAX_WALK_PLIES`] に達した。定跡はまだ続いている可能性がある。
    DepthCap,
    /// 指せない手がある。定跡が壊れているか、開始局面の異なる定跡。ほかの候補手の線は進められることが多い。
    BrokenMove,
}

/// `start` から `moves` の手をそれぞれ指し、その先は定跡の先頭の手を続けて指す。
///
/// `moves` の順に線を返す。評価値では選び直さない。定跡を引く回数は、`moves` の数 × [`MAX_WALK_PLIES`] を超えない。
///
/// # Errors
///
/// [`BookReader::find`] が失敗した場合と、`start` を局面にできない場合（[`BookError::InvalidKey`]）に返す。
/// 途中の手を指せない場合はエラーにせず、その線を [`BookWalkStop::BrokenMove`] で返す。
pub fn walk<B, S>(book: &mut B, start: &BookKey, moves: &[S]) -> Result<Vec<BookLine>, BookError>
where
    B: BookReader + ?Sized,
    S: AsRef<str>,
{
    let position = start.to_position()?;
    moves
        .iter()
        .map(|first| walk_line(book, &position, first.as_ref()))
        .collect()
}

fn walk_line<B: BookReader + ?Sized>(
    book: &mut B,
    start: &Position,
    first: &str,
) -> Result<BookLine, BookError> {
    let line = |plies, stopped| BookLine {
        usi_move: first.to_string(),
        plies,
        stopped,
    };
    let mut position = start.clone();
    let mut next = first.to_string();
    let mut plies = 0;
    loop {
        let played = position
            .create_move_by_usi(&next)
            .filter(|played| moves_or_drops_a_hand_piece(played.from()))
            .is_some_and(|played| position.do_move(played, DoMoveOption::default()));
        if !played {
            return Ok(line(plies, BookWalkStop::BrokenMove));
        }
        // 指した後の駒の数が1組を超える局面も、指せない手として線を止める。
        let Ok(key) = BookKey::from_position(&position) else {
            return Ok(line(plies, BookWalkStop::BrokenMove));
        };
        plies += 1;
        if plies >= MAX_WALK_PLIES {
            return Ok(line(plies, BookWalkStop::DepthCap));
        }
        match book
            .find(&key)?
            .and_then(|entry| entry.moves.into_iter().next())
        {
            Some(top) => next = top.usi_move,
            None => return Ok(line(plies, BookWalkStop::OutOfBook)),
        }
    }
}

/// [`Position::do_move`] は、玉と成った駒を打つ手を持ち駒の枚数を見ずに受け入れるため、先に除く。
fn moves_or_drops_a_hand_piece(from: MoveFrom) -> bool {
    match from {
        MoveFrom::Square(_) => true,
        MoveFrom::Drop(kind) => HAND_PIECE_TYPES.contains(&kind),
    }
}

#[cfg(test)]
mod tests;
