//! 定跡の鍵。

use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

use oxshogi::{count_not_existing_pieces, Color, PieceType, Position, Square};

use crate::error::{excerpt, InvalidBookKeyError};

/// 局面を定跡で引く鍵。SFEN から手数を省いた `盤面 手番 持ち駒` の文字列。
///
/// 同じ局面は、空きマスの数字の分け方、持ち駒の並び、手数が違っても同じ鍵になる。手数を区別しないため、やねうら王の
/// `IgnoreBookPly` を有効にした場合と同じ引き方になる。
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BookKey(String);

impl BookKey {
    /// 局面の鍵を作る。
    ///
    /// # Errors
    ///
    /// 駒の数が1組（歩 18、香・桂・銀・金 4、角・飛・玉 2）を超える場合と、片方の側に玉が2枚以上ある場合に、
    /// [`InvalidBookKeyError::TooManyPieces`] を返す。
    pub fn from_position(position: &Position) -> Result<Self, InvalidBookKeyError> {
        check_piece_counts(position)?;
        let mut key = position.sfen_without_ply();
        // 展開した定跡は大量の鍵を保持し続けるため、余分な容量を持たせない。
        key.shrink_to_fit();
        Ok(Self(key))
    }

    /// 鍵の文字列を返す。
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// 鍵の局面を返す。
    ///
    /// # Errors
    ///
    /// 鍵を SFEN として読めない場合に [`InvalidBookKeyError::InvalidSfen`] を返す。作成済みの鍵では起きない。
    pub fn to_position(&self) -> Result<Position, InvalidBookKeyError> {
        parse_sfen(&self.0)
    }
}

impl fmt::Display for BookKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for BookKey {
    type Err = InvalidBookKeyError;

    /// 局面の文字列から鍵を作る。
    ///
    /// SFEN（手数は省略できる）、その前に `sfen` か `position sfen` を付けたもの、`startpos`、`position startpos` を受け取る。
    /// `moves` が付いていれば、[`InvalidBookKeyError::MovesAttached`] を返す。指し手を無視すると、別の局面の候補手を返すことになるため。
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        parse_position(text).map(|(key, _)| key)
    }
}

/// 局面の文字列から、鍵と手数を読む。手数の欄を `u32` の 10 進数として読めなければ、手数は `None` にする。
pub(crate) fn parse_position(text: &str) -> Result<(BookKey, Option<u32>), InvalidBookKeyError> {
    let mut words = text.split_whitespace().peekable();
    if words.peek() == Some(&"position") {
        words.next();
    }
    if words.peek() == Some(&"startpos") {
        words.next();
        reject_rest(&mut words)?;
        return Ok((BookKey::from_position(&Position::new())?, None));
    }
    if words.peek() == Some(&"sfen") {
        words.next();
    }
    let board = words.next().ok_or(InvalidBookKeyError::Empty)?;
    let (Some(color), Some(hand)) = (words.next(), words.next()) else {
        return Err(InvalidBookKeyError::Incomplete);
    };
    let ply = match words.next() {
        Some("moves") => return Err(InvalidBookKeyError::MovesAttached),
        ply => ply,
    };
    reject_rest(&mut words)?;

    let fields = [Some(board), Some(color), Some(hand), ply];
    let sfen = joined_by_single_spaces(text, &fields).map_or_else(
        || {
            Cow::Owned(
                fields
                    .iter()
                    .flatten()
                    .copied()
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        },
        Cow::Borrowed,
    );
    let position = parse_sfen(&sfen)?;
    let ply = ply.and_then(|ply| {
        ply.bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| ply.parse().ok())
            .flatten()
    });
    Ok((BookKey::from_position(&position)?, ply))
}

/// `text` から切り出した語が空白1つずつで並んでいれば、`text` のその範囲を返す。
///
/// 定跡の局面の行はほとんどがこの形なので、文字列を作り直さずに済む。
fn joined_by_single_spaces<'a>(text: &'a str, fields: &[Option<&str>]) -> Option<&'a str> {
    let mut words = fields.iter().flatten();
    let first = words.next()?;
    let start = (first.as_ptr() as usize).checked_sub(text.as_ptr() as usize)?;
    let mut end = start + first.len();
    for word in words {
        let at = (word.as_ptr() as usize).checked_sub(text.as_ptr() as usize)?;
        if at != end + 1 || text.as_bytes().get(end) != Some(&b' ') {
            return None;
        }
        end = at + word.len();
    }
    text.get(start..end)
}

fn parse_sfen(sfen: &str) -> Result<Position, InvalidBookKeyError> {
    Position::parse_sfen(sfen).map_err(|reason| InvalidBookKeyError::InvalidSfen {
        excerpt: excerpt(sfen),
        reason,
    })
}

fn reject_rest<'a>(words: &mut impl Iterator<Item = &'a str>) -> Result<(), InvalidBookKeyError> {
    match words.next() {
        None => Ok(()),
        Some("moves") => Err(InvalidBookKeyError::MovesAttached),
        Some(extra) => Err(InvalidBookKeyError::ExtraToken(excerpt(extra))),
    }
}

fn check_piece_counts(position: &Position) -> Result<(), InvalidBookKeyError> {
    let missing = count_not_existing_pieces(position);
    let unpromoted = [
        PieceType::Pawn,
        PieceType::Lance,
        PieceType::Knight,
        PieceType::Silver,
        PieceType::Gold,
        PieceType::Bishop,
        PieceType::Rook,
        PieceType::King,
    ];
    if unpromoted.into_iter().any(|kind| missing[kind] < 0) {
        return Err(InvalidBookKeyError::TooManyPieces);
    }
    let (mut black_kings, mut white_kings) = (0, 0);
    for square in Square::ALL {
        match position.board().at(square) {
            Some(piece) if piece.kind() == PieceType::King => match piece.color() {
                Color::Black => black_kings += 1,
                Color::White => white_kings += 1,
            },
            _ => {}
        }
    }
    // 合計の枚数だけでは、片方の側に玉が2枚あり、もう片方にない局面を見つけられない。
    if black_kings > 1 || white_kings > 1 {
        return Err(InvalidBookKeyError::TooManyPieces);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
