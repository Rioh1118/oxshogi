//! 指し手と特殊な指し手。USI の指し手の読み書き。
//!
//! `move` は Rust の予約語なので、モジュールの名前を `moves` にした。

use std::fmt;

use crate::color::Color;
use crate::piece::{piece_type_to_sfen, Piece, PieceType};
use crate::square::Square;

/// 指し手の移動元。盤の升か、打つ持ち駒の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(untagged)
)]
pub enum MoveFrom {
    /// 盤の升から動かす。
    Square(Square),
    /// 持ち駒のこの種類の駒を打つ。
    Drop(PieceType),
}

/// 指し手。
///
/// 欄は合法かを問わずに持つ。局面の上で作るのは局面の側（[`crate::Position::create_move`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(rename_all = "camelCase"),
    // JS の値では、取った駒が無いことを `null` で表す。
    tsify(missing_as_null)
)]
pub struct Move {
    from: MoveFrom,
    to: Square,
    promote: bool,
    color: Color,
    piece_type: PieceType,
    captured_piece_type: Option<PieceType>,
}

impl Move {
    /// 指し手を作る。`piece_type` は動かす前の駒の種類、`captured_piece_type` は取る駒の種類（取らなければ `None`）。
    pub const fn new(
        from: MoveFrom,
        to: Square,
        promote: bool,
        color: Color,
        piece_type: PieceType,
        captured_piece_type: Option<PieceType>,
    ) -> Self {
        Self {
            from,
            to,
            promote,
            color,
            piece_type,
            captured_piece_type,
        }
    }

    /// 移動元。
    pub const fn from(self) -> MoveFrom {
        self.from
    }

    /// 移動元を `from` に書き換える。
    pub fn set_from(&mut self, from: MoveFrom) {
        self.from = from;
    }

    /// 移動先。
    pub const fn to(self) -> Square {
        self.to
    }

    /// 移動先を `to` に書き換える。
    pub fn set_to(&mut self, to: Square) {
        self.to = to;
    }

    /// 成るなら真。
    pub const fn promote(self) -> bool {
        self.promote
    }

    /// 成るかを `promote` に書き換える。
    pub fn set_promote(&mut self, promote: bool) {
        self.promote = promote;
    }

    /// 指す側の手番。
    pub const fn color(self) -> Color {
        self.color
    }

    /// 指す側の手番を `color` に書き換える。
    pub fn set_color(&mut self, color: Color) {
        self.color = color;
    }

    /// 動かす前の駒の種類。
    pub const fn piece_type(self) -> PieceType {
        self.piece_type
    }

    /// 動かす前の駒の種類を `piece_type` に書き換える。
    pub fn set_piece_type(&mut self, piece_type: PieceType) {
        self.piece_type = piece_type;
    }

    /// 取る駒の種類。取らなければ `None`。
    pub const fn captured_piece_type(self) -> Option<PieceType> {
        self.captured_piece_type
    }

    /// 取る駒の種類を `captured_piece_type` に書き換える。
    pub fn set_captured_piece_type(&mut self, captured_piece_type: Option<PieceType>) {
        self.captured_piece_type = captured_piece_type;
    }

    /// 成る手を返す。ほかの欄は同じ。成れない駒でも成る手にする。
    pub const fn with_promote(self) -> Self {
        Self {
            promote: true,
            ..self
        }
    }

    /// USI の指し手の文字列（`7g7f`、`P*5e`、`8h2b+`）。
    ///
    /// 打つ手は駒の種類を先手の SFEN の文字で書く。成った駒の種類は `+P*5e` のように `+` が付く。
    /// 盤の外の升は [`Square::usi`] と同じく書く。
    pub fn usi(self) -> String {
        let mut usi = String::with_capacity(5);
        // String へ書く `fmt::Write` は失敗しない。
        let _ = self.write_usi(&mut usi);
        usi
    }

    /// [`Move::usi`] の文字列を `out` へ書く。文字列を作らずに、手の並びを1つの文字列やストリームへ書くときに使う。
    ///
    /// # Errors
    ///
    /// `out` の書き込みが失敗したとき（`String` へ書くなら失敗しない）。
    pub fn write_usi(self, out: &mut impl fmt::Write) -> fmt::Result {
        match self.from {
            MoveFrom::Square(square) => square.write_usi(out)?,
            MoveFrom::Drop(kind) => {
                out.write_str(piece_type_to_sfen(kind))?;
                out.write_char('*')?;
            }
        }
        self.to.write_usi(out)?;
        if self.promote {
            out.write_char('+')?;
        }
        Ok(())
    }

    /// [`Move::usi`] が `text` と同じか。文字列を作らずに比べる。
    pub(crate) fn is_usi(self, text: &str) -> bool {
        let mut rest = SameText { rest: text };
        self.write_usi(&mut rest).is_ok() && rest.rest.is_empty()
    }
}

/// 書かれた文字列を、`rest` の頭と比べて進める書き先。違えば書き込みを失敗にする。
struct SameText<'a> {
    rest: &'a str,
}

impl fmt::Write for SameText<'_> {
    fn write_str(&mut self, written: &str) -> fmt::Result {
        self.rest = self.rest.strip_prefix(written).ok_or(fmt::Error)?;
        Ok(())
    }
}

/// USI の指し手の文字列を読み、移動元・移動先・成るかを返す。読めなければ `None`。
///
/// 2文字目が `*` なら打つ手で、1文字目を SFEN の駒の文字として読み、駒の種類だけを使う（`p*5e` も歩を打つ手）。
/// 移動先の後ろは5文字目の `+` だけを見て、ほかの文字は見ない（`7g7f+xyz` は成る手）。
/// 打つ手の後ろの `+` も成るとして返す。
pub fn parse_usi_move(usi_move: &str) -> Option<(MoveFrom, Square, bool)> {
    let bytes = usi_move.as_bytes();
    let from = if bytes.get(1) == Some(&b'*') {
        // 2バイト目が `*` なら1文字目は1バイトで、0..1 は文字の境目。
        let piece = Piece::from_sfen(usi_move.get(..1)?)?;
        MoveFrom::Drop(piece.kind())
    } else {
        MoveFrom::Square(Square::from_usi(usi_move)?)
    };
    // 移動元を読めたなら先頭の2文字は1バイトずつで、2 は文字の境目。UTF-16 の位置で切っても同じ所になる。
    let to = Square::from_usi(usi_move.get(2..)?)?;
    let promote = bytes.get(4) == Some(&b'+');
    Some((from, to, promote))
}

/// 決まった種類の特殊な指し手の種類。各値の説明は表示の文字列（[`crate::text::format_special_move`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(rename_all = "camelCase")
)]
pub enum SpecialMoveType {
    /// 開始局面。棋譜の最初のノードが持つ
    Start,
    /// 中断
    Interrupt,
    /// 投了
    Resign,
    /// 最大手数
    MaxMoves,
    /// 持将棋
    Impass,
    /// 引き分け
    Draw,
    /// 千日手
    RepetitionDraw,
    /// 詰み
    Mate,
    /// 不詰
    NoMate,
    /// 切れ負け
    Timeout,
    /// 反則勝ち。手番の側の勝ちで、直前の指し手が反則
    FoulWin,
    /// 反則負け。手番の側の負け
    FoulLose,
    /// 入玉
    EnteringOfKing,
    /// 不戦勝
    WinByDefault,
    /// 不戦敗
    LoseByDefault,
    /// トライ
    Try,
}

/// 決まった種類の特殊な指し手。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify)
)]
pub struct PredefinedSpecialMove {
    #[cfg_attr(feature = "tsify", serde(rename = "type"))]
    kind: SpecialMoveType,
}

impl PredefinedSpecialMove {
    /// 特殊な指し手の種類。
    pub const fn kind(self) -> SpecialMoveType {
        self.kind
    }
}

/// 決まった種類に無い、名前だけを持つ特殊な指し手。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(tag = "type", rename = "any")
)]
pub struct AnySpecialMove {
    name: String,
}

impl AnySpecialMove {
    /// 特殊な指し手の名前。
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// 特殊な指し手。決まった種類のものか、名前だけを持つもの。
///
/// 等しいのは、決まった種類どうしで種類が同じとき、名前だけのものどうしで名前が同じとき。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(untagged)
)]
pub enum SpecialMove {
    /// 決まった種類の特殊な指し手。
    Predefined(PredefinedSpecialMove),
    /// 名前だけを持つ特殊な指し手。
    Any(AnySpecialMove),
}

impl From<PredefinedSpecialMove> for SpecialMove {
    fn from(special_move: PredefinedSpecialMove) -> Self {
        Self::Predefined(special_move)
    }
}

impl From<AnySpecialMove> for SpecialMove {
    fn from(special_move: AnySpecialMove) -> Self {
        Self::Any(special_move)
    }
}

/// 指し手か特殊な指し手。棋譜のノードが持つ手。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(untagged)
)]
pub enum MoveOrSpecialMove {
    /// 指し手。
    Move(Move),
    /// 特殊な指し手。
    Special(SpecialMove),
}

impl From<Move> for MoveOrSpecialMove {
    fn from(value: Move) -> Self {
        Self::Move(value)
    }
}

impl From<SpecialMove> for MoveOrSpecialMove {
    fn from(special_move: SpecialMove) -> Self {
        Self::Special(special_move)
    }
}

/// 決まった種類 `kind` の特殊な指し手を作る。
pub const fn special_move(kind: SpecialMoveType) -> PredefinedSpecialMove {
    PredefinedSpecialMove { kind }
}

/// 名前 `name` だけを持つ特殊な指し手を作る。
pub fn any_special_move(name: impl Into<String>) -> AnySpecialMove {
    AnySpecialMove { name: name.into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piece::PIECE_TYPES;

    /// 直す前の `Move::usi`。升ごと・移動元ごとに文字列を作って繋いでいた。
    fn usi_by_joining(played: Move) -> String {
        let from = match played.from() {
            MoveFrom::Square(square) => square.usi(),
            MoveFrom::Drop(kind) => format!("{}*", piece_type_to_sfen(kind)),
        };
        let promote = if played.promote() { "+" } else { "" };
        format!("{from}{}{promote}", played.to().usi())
    }

    /// 盤の中と外の升。盤の外は、段が外で `NaN` になるものと、筋だけが外のものと、`i32` の端。
    fn squares() -> Vec<Square> {
        let mut squares: Vec<Square> = (-1..=11)
            .flat_map(|file| (-1..=11).map(move |rank| Square::new(file, rank)))
            .collect();
        squares.extend([
            Square::new(i32::MIN, 1),
            Square::new(i32::MAX, 9),
            Square::new(5, i32::MIN),
            Square::new(5, i32::MAX),
        ]);
        squares
    }

    #[test]
    fn writing_the_usi_spells_the_same_as_joining_the_parts() {
        let squares = squares();
        let froms: Vec<MoveFrom> = squares
            .iter()
            .map(|&square| MoveFrom::Square(square))
            .chain(PIECE_TYPES.iter().map(|&kind| MoveFrom::Drop(kind)))
            .collect();
        let mut checked = 0;
        for &from in &froms {
            for &to in &squares {
                for promote in [false, true] {
                    for color in [Color::Black, Color::White] {
                        let played = Move::new(from, to, promote, color, PieceType::Silver, None);
                        let expected = usi_by_joining(played);
                        assert_eq!(played.usi(), expected);
                        assert!(played.is_usi(&expected), "{expected}");
                        // 1字足す・1字欠く・1字違うと、同じでない。
                        assert!(!played.is_usi(&format!("{expected}x")), "{expected}");
                        assert!(
                            !played.is_usi(&expected[..expected.len() - 1]),
                            "{expected}"
                        );
                        let mut changed = expected.clone();
                        let last = changed.pop().unwrap_or_default();
                        changed.push(if last == 'a' { 'b' } else { 'a' });
                        assert!(!played.is_usi(&changed), "{expected} {changed}");
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 100_000, "{checked}");
    }
}
