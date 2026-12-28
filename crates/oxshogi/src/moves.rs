//! 指し手と特殊な指し手。

use std::fmt;

use crate::color::Color;
use crate::piece::{piece_type_to_sfen, Piece, PieceType};
use crate::square::Square;

/// 指し手の移動元。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(untagged)
)]
pub enum MoveFrom {
    /// 盤の駒を動かす。値は動かす前のマス目。
    Square(Square),
    /// 持ち駒を打つ。値は打つ駒の種類。
    Drop(PieceType),
}

/// 指し手。
///
/// 規則に合わない手も表せる。局面に合う手は [`Position::create_move`](crate::Position::create_move) で作る。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(rename_all = "camelCase"),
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
    /// 指し手を作る。値の組み合わせは検査しない。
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

    /// 移動元を変更する。
    pub fn set_from(&mut self, from: MoveFrom) {
        self.from = from;
    }

    /// 移動先。
    pub const fn to(self) -> Square {
        self.to
    }

    /// 移動先を変更する。
    pub fn set_to(&mut self, to: Square) {
        self.to = to;
    }

    /// この手で成るなら真。
    pub const fn promote(self) -> bool {
        self.promote
    }

    /// この手で成るかどうかを変更する。
    pub fn set_promote(&mut self, promote: bool) {
        self.promote = promote;
    }

    /// 指す側。
    pub const fn color(self) -> Color {
        self.color
    }

    /// 指す側を変更する。
    pub fn set_color(&mut self, color: Color) {
        self.color = color;
    }

    /// 動かす駒の、動かす前の種類。
    pub const fn piece_type(self) -> PieceType {
        self.piece_type
    }

    /// 動かす駒の種類を変更する。
    pub fn set_piece_type(&mut self, piece_type: PieceType) {
        self.piece_type = piece_type;
    }

    /// 取る駒の種類。取らなければ `None`。
    pub const fn captured_piece_type(self) -> Option<PieceType> {
        self.captured_piece_type
    }

    /// 取る駒の種類を変更する。
    pub fn set_captured_piece_type(&mut self, captured_piece_type: Option<PieceType>) {
        self.captured_piece_type = captured_piece_type;
    }

    /// この手を、成る手にして返す。成れる駒かどうかは検査しない。
    pub const fn with_promote(self) -> Self {
        Self {
            promote: true,
            ..self
        }
    }

    /// USI の表記（`7g7f`、`8h2b+`、`P*5e`）を返す。
    pub fn usi(self) -> String {
        let mut usi = String::with_capacity(5);
        let _ = self.write_usi(&mut usi);
        usi
    }

    /// [`Move::usi`] の文字列を `out` に書く。
    ///
    /// # Errors
    ///
    /// `out` への書き込みが失敗した場合に返す。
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

    /// USI の表記が `text` と一致するなら真を返す。
    pub(crate) fn is_usi(self, text: &str) -> bool {
        let mut rest = SameText { rest: text };
        self.write_usi(&mut rest).is_ok() && rest.rest.is_empty()
    }
}

/// 書かれた文字列が `rest` の先頭と一致する間だけ、書き込みに成功する書き込み先。
struct SameText<'a> {
    rest: &'a str,
}

impl fmt::Write for SameText<'_> {
    fn write_str(&mut self, written: &str) -> fmt::Result {
        self.rest = self.rest.strip_prefix(written).ok_or(fmt::Error)?;
        Ok(())
    }
}

/// USI の指し手を読み、移動元、移動先、成るかどうかを返す。読めなければ `None` を返す。
///
/// 打つ駒は小文字でも読む。5文字目は `+` かどうかだけを見て、6文字目以降は無視する。
/// 打つ手の後ろに `+` があっても、成ると読む。
pub fn parse_usi_move(usi_move: &str) -> Option<(MoveFrom, Square, bool)> {
    let bytes = usi_move.as_bytes();
    let from = if bytes.get(1) == Some(&b'*') {
        let piece = Piece::from_sfen(usi_move.get(..1)?)?;
        MoveFrom::Drop(piece.kind())
    } else {
        MoveFrom::Square(Square::from_usi(usi_move)?)
    };
    let to = Square::from_usi(usi_move.get(2..)?)?;
    let promote = bytes.get(4) == Some(&b'+');
    Some((from, to, promote))
}

/// 名前が決まっている特殊な指し手の種類。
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
    /// 反則勝ち。直前の指し手が反則で、手番の側が勝つ
    FoulWin,
    /// 反則負け。手番の側が負ける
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

/// 名前が決まっている特殊な指し手。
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

/// [`SpecialMoveType`] にない、名前だけを持つ特殊な指し手。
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
    /// 棋譜に書かれた名前。
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// 特殊な指し手。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(untagged)
)]
pub enum SpecialMove {
    /// 名前が決まっているもの。
    Predefined(PredefinedSpecialMove),
    /// 名前だけを持つもの。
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

/// 棋譜のノードが持つ手。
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

/// `kind` の特殊な指し手を作る。
pub const fn special_move(kind: SpecialMoveType) -> PredefinedSpecialMove {
    PredefinedSpecialMove { kind }
}

/// 名前だけを持つ特殊な指し手を作る。
pub fn any_special_move(name: impl Into<String>) -> AnySpecialMove {
    AnySpecialMove { name: name.into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piece::PIECE_TYPES;

    fn usi_by_joining(played: Move) -> String {
        let from = match played.from() {
            MoveFrom::Square(square) => square.usi(),
            MoveFrom::Drop(kind) => format!("{}*", piece_type_to_sfen(kind)),
        };
        let promote = if played.promote() { "+" } else { "" };
        format!("{from}{}{promote}", played.to().usi())
    }

    /// 盤の中のマス目と、段または筋が盤の外のマス目。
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
