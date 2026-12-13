//! 指し手と特殊な指し手。USI の指し手の読み書き。
//!
//! tsshogi のモジュール `move` に当たる。`move` は Rust の予約語なので `moves` に置く。

use crate::color::Color;
use crate::piece::{piece_type_to_sfen, Piece, PieceType};
use crate::square::Square;

/// 指し手の移動元。盤の升か、打つ持ち駒の種類。
///
/// tsshogi の `Move.from` は `Square | PieceType` で、駒の種類のときは打つ手。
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
/// 欄は合法かを問わずに持つ。局面の上で作るのは局面の側（tsshogi の `Position.createMove`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(rename_all = "camelCase"),
    // tsshogi の `Move.capturedPieceType` は `PieceType | null`。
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
        let from = match self.from {
            MoveFrom::Square(square) => square.usi(),
            MoveFrom::Drop(kind) => format!("{}*", piece_type_to_sfen(kind)),
        };
        let promote = if self.promote { "+" } else { "" };
        format!("{from}{}{promote}", self.to.usi())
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
    // 移動元を読めたなら先頭の2文字は1バイトずつで、2 は文字の境目。tsshogi は UTF-16 の位置で切るが、同じ所になる。
    let to = Square::from_usi(usi_move.get(2..)?)?;
    let promote = bytes.get(4) == Some(&b'+');
    Some((from, to, promote))
}

/// 決まった種類の特殊な指し手の種類。各値の説明は tsshogi の表示の文字列（`formatSpecialMove`）。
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
///
/// tsshogi は名前を付けずに `Move | SpecialMove` と書く。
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

/// 決まった種類の特殊な指し手なら真を返す。指し手と、名前だけの特殊な指し手は偽。
pub fn is_known_special_move(candidate: &MoveOrSpecialMove) -> bool {
    matches!(
        candidate,
        MoveOrSpecialMove::Special(SpecialMove::Predefined(_))
    )
}

/// 同じ特殊な指し手なら真を返す。`a == b` と同じ。
pub fn are_same_special_moves(a: &SpecialMove, b: &SpecialMove) -> bool {
    a == b
}

/// 同じ手なら真を返す。指し手どうしは全部の欄を比べ、指し手と特殊な指し手は偽。`a == b` と同じ。
pub fn are_same_moves(a: &MoveOrSpecialMove, b: &MoveOrSpecialMove) -> bool {
    a == b
}
