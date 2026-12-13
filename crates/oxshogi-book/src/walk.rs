//! 候補手の先を、定跡が続く限り辿る。
//!
//! 局面を進めるのは `oxshogi` の `Position`（合法かを見る）。辿った局面は [`BookKey::from_position`] で鍵にし、
//! SFEN の文字列を読まない。

use oxshogi::{DoMoveOption, MoveFrom, Position, HAND_PIECE_TYPES};

use crate::error::BookError;
use crate::key::BookKey;
use crate::reader::BookReader;

/// 1本の線を辿る上限（手数）。
///
/// 鍵は手数を持たないので、同じ局面へ戻る線を含む定跡は無限に続く。止める値が要り、64 手は実物の定跡が切れるより先に
/// 当たることが起きにくい長さ（obs-shogi と同じ値）。当たったことは [`BookWalkStop::DepthCap`] で返す。
pub const MAX_WALK_PLIES: u32 = 64;

/// 候補手1本を辿った結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookLine {
    /// 辿り始めた手。渡された文字列のまま返す（並べ替えた後に添字で引いて、別の手の長さを読まないように）。
    pub usi_move: String,
    /// 定跡に沿って進めた手数。辿り始めた手を含む。`1` はその手は指せたが、指した先が定跡に無いこと。`0` は辿り始めた
    /// 手も指せなかったこと（[`BookWalkStop::BrokenMove`]）。
    pub plies: u32,
    /// 辿るのをやめた理由。
    pub stopped: BookWalkStop,
}

/// 辿るのをやめた理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum BookWalkStop {
    /// 進めた先が定跡に無かった。普通の終わり方。
    OutOfBook,
    /// [`MAX_WALK_PLIES`] に当たった。まだ続いているかもしれない。
    DepthCap,
    /// 定跡に書かれた手（か渡された手）が、その局面で指せなかった。定跡が壊れているか、別の初期配置の定跡。1本の線が
    /// 壊れているだけで、ほかの候補手は辿れることが多いので、失敗にせずにこの値で返す。
    BrokenMove,
}

/// 局面 `start` の候補手 `moves` それぞれの先を、定跡が続く限り辿る。返る並びは `moves` と同じ。
///
/// 辿る先は、引いた項目の候補手の先頭（定跡に書かれた順）。評価値で選び直さない。仕事の量は `moves` の数 ×
/// [`MAX_WALK_PLIES`] 回の引き当てで頭打ちになる。
///
/// # Errors
///
/// 定跡を引いて返った失敗（[`BookReader::find`]）と、`start` を局面にできないとき（[`BookError::InvalidKey`]。
/// [`BookKey`] の読み手を通った鍵では起きない）。辿った先の手が指せない、または鍵にできない局面へ進むときは失敗にせず、
/// その線を [`BookWalkStop::BrokenMove`] で返す。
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
        // 上で断った打つ手のほかにも、駒が1組を超える局面へ進む手があれば、その手を指せない手として線だけを止める。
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

/// 盤の駒を動かす手か、持ち駒になる種類（飛・角・金・銀・桂・香・歩）を打つ手か。
///
/// `Position` は玉と成った駒を打つ手を、持ち駒の枚数を見ずに通す。定跡を辿る経路では、そういう手を指せない手として扱う。
fn moves_or_drops_a_hand_piece(from: MoveFrom) -> bool {
    match from {
        MoveFrom::Square(_) => true,
        MoveFrom::Drop(kind) => HAND_PIECE_TYPES.contains(&kind),
    }
}

#[cfg(test)]
mod tests;
