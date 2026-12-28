//! 局面と、局面の上の規則。

mod editing;
mod jishogi;
mod violation;

pub use editing::{EditFrom, EditMove, EditTo, PositionChange};

pub use jishogi::{
    count_jishogi_declaration_point, count_jishogi_point, judge_jishogi_declaration, try_square,
    JishogiDeclarationResult, JishogiDeclarationRule,
};
pub use violation::RuleViolation;

use std::fmt::Write as _;
use std::ops::Index;

use crate::board::{Board, PowerDetectionOption};
use crate::color::{color_to_sfen, is_valid_sfen_color, parse_sfen_color, reverse_color, Color};
use crate::direction::{
    movable_directions, movement_table, resolve_move_type, vector_to_direction_and_distance,
    Direction, MoveType, DIRECTION_TO_DELTA_MAP,
};
use crate::errors::InvalidSfenError;
use crate::hand::Hand;
use crate::moves::{parse_usi_move, Move, MoveFrom};
use crate::piece::{Piece, PieceType, HAND_PIECE_TYPES};
use crate::square::Square;

/// 局面の SFEN の文字列に確保する容量。やねうら王の定跡 225 万局面では、手数を除いて最も長いもので 89 文字だった。
const SFEN_CAPACITY: usize = 96;

/// 名前の付いた開始局面。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(rename_all = "camelCase")
)]
pub enum InitialPositionType {
    /// 平手
    Standard,
    /// 駒が1枚もない盤
    Empty,
    /// 香落ち。１一の香を落とす（R-HC-002）
    HandicapLance,
    /// 右香落ち。９一の香を落とす
    HandicapRightLance,
    /// 角落ち
    HandicapBishop,
    /// 飛車落ち
    HandicapRook,
    /// 飛香落ち。飛と１一の香を落とす
    HandicapRookLance,
    /// 二枚落ち
    Handicap2Pieces,
    /// 四枚落ち
    Handicap4Pieces,
    /// 六枚落ち
    Handicap6Pieces,
    /// 八枚落ち
    Handicap8Pieces,
    /// 十枚落ち
    Handicap10Pieces,
    /// 詰将棋。後手の玉だけを盤に置き、残りの駒は後手が持つ
    TsumeShogi,
    /// 双玉の詰将棋。両者の玉を盤に置き、残りの駒は後手が持つ
    TsumeShogi2Kings,
}

/// 名前の付いた開始局面の SFEN。駒落ちは、上手が先に指すため後手番になる（R-RULE-006）。
#[derive(Debug, Clone, Copy)]
pub struct InitialPositionSfen;

impl InitialPositionSfen {
    /// 平手
    pub const STANDARD: &'static str =
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1";
    /// 駒が1枚もない盤
    pub const EMPTY: &'static str = "9/9/9/9/9/9/9/9/9 b - 1";
    /// 香落ち
    pub const HANDICAP_LANCE: &'static str =
        "lnsgkgsn1/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1";
    /// 右香落ち
    pub const HANDICAP_RIGHT_LANCE: &'static str =
        "1nsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1";
    /// 角落ち
    pub const HANDICAP_BISHOP: &'static str =
        "lnsgkgsnl/1r7/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1";
    /// 飛車落ち
    pub const HANDICAP_ROOK: &'static str =
        "lnsgkgsnl/7b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1";
    /// 飛香落ち
    pub const HANDICAP_ROOK_LANCE: &'static str =
        "lnsgkgsn1/7b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1";
    /// 二枚落ち
    pub const HANDICAP_2PIECES: &'static str =
        "lnsgkgsnl/9/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1";
    /// 四枚落ち
    pub const HANDICAP_4PIECES: &'static str =
        "1nsgkgsn1/9/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1";
    /// 六枚落ち
    pub const HANDICAP_6PIECES: &'static str =
        "2sgkgs2/9/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1";
    /// 八枚落ち
    pub const HANDICAP_8PIECES: &'static str =
        "3gkg3/9/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1";
    /// 十枚落ち
    pub const HANDICAP_10PIECES: &'static str =
        "4k4/9/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1";
    /// 詰将棋
    pub const TSUME_SHOGI: &'static str = "4k4/9/9/9/9/9/9/9/9 b 2r2b4g4s4n4l18p 1";
    /// 双玉の詰将棋
    pub const TSUME_SHOGI_2KINGS: &'static str = "4k4/9/9/9/9/9/9/9/4K4 b 2r2b4g4s4n4l18p 1";
}

/// 開始局面の SFEN を返す。
pub const fn initial_position_type_to_sfen(kind: InitialPositionType) -> &'static str {
    match kind {
        InitialPositionType::Standard => InitialPositionSfen::STANDARD,
        InitialPositionType::Empty => InitialPositionSfen::EMPTY,
        InitialPositionType::HandicapLance => InitialPositionSfen::HANDICAP_LANCE,
        InitialPositionType::HandicapRightLance => InitialPositionSfen::HANDICAP_RIGHT_LANCE,
        InitialPositionType::HandicapBishop => InitialPositionSfen::HANDICAP_BISHOP,
        InitialPositionType::HandicapRook => InitialPositionSfen::HANDICAP_ROOK,
        InitialPositionType::HandicapRookLance => InitialPositionSfen::HANDICAP_ROOK_LANCE,
        InitialPositionType::Handicap2Pieces => InitialPositionSfen::HANDICAP_2PIECES,
        InitialPositionType::Handicap4Pieces => InitialPositionSfen::HANDICAP_4PIECES,
        InitialPositionType::Handicap6Pieces => InitialPositionSfen::HANDICAP_6PIECES,
        InitialPositionType::Handicap8Pieces => InitialPositionSfen::HANDICAP_8PIECES,
        InitialPositionType::Handicap10Pieces => InitialPositionSfen::HANDICAP_10PIECES,
        InitialPositionType::TsumeShogi => InitialPositionSfen::TSUME_SHOGI,
        InitialPositionType::TsumeShogi2Kings => InitialPositionSfen::TSUME_SHOGI_2KINGS,
    }
}

/// `color` の側の駒が成れる段なら真を返す。盤の中の段かどうかは検査しない。
pub const fn is_promotable_rank(color: Color, rank: i32) -> bool {
    match color {
        Color::Black => rank <= 3,
        Color::White => rank >= 7,
    }
}

/// `color` の側の `kind` が、この段で行き所のない駒になるなら真を返す。
const fn is_invalid_rank(color: Color, kind: PieceType, rank: i32) -> bool {
    match (color, kind) {
        (Color::Black, PieceType::Pawn | PieceType::Lance) => rank == 1,
        (Color::Black, PieceType::Knight) => rank == 1 || rank == 2,
        (Color::White, PieceType::Pawn | PieceType::Lance) => rank == 9,
        (Color::White, PieceType::Knight) => rank == 9 || rank == 8,
        _ => false,
    }
}

fn pawn_exists(color: Color, board: &Board, file: i32) -> bool {
    let pawn = Piece::new(color, PieceType::Pawn);
    (1..=9).any(|rank| board.at(Square::new(file, rank)) == Some(pawn))
}

fn is_hand_piece_type(kind: PieceType) -> bool {
    HAND_PIECE_TYPES.contains(&kind)
}

/// [`Position::do_move`] の設定。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(default, rename_all = "camelCase")
)]
pub struct DoMoveOption {
    /// 真なら、合法手かどうかを検査せずに指す。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub ignore_validation: bool,
}

/// 盤面、両者の持ち駒、手番の組。
///
/// 規則に反した局面も表せる。反している点は [`Position::list_rule_violations`] で調べる。
/// 合法手かどうかを検査せずに指すと、持ち駒の枚数が負になることがある。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Position {
    board: Board,
    color: Color,
    black_hand: Hand,
    white_hand: Hand,
}

impl Default for Position {
    fn default() -> Self {
        Self::new()
    }
}

impl Position {
    /// 平手の開始局面を作る。
    pub fn new() -> Self {
        Self {
            board: Board::new(),
            color: Color::Black,
            black_hand: Hand::new(),
            white_hand: Hand::new(),
        }
    }

    /// 盤面、手番、両者の持ち駒から作る。規則に反していても受け取る。
    pub fn from_parts(board: Board, color: Color, black_hand: Hand, white_hand: Hand) -> Self {
        Self {
            board,
            color,
            black_hand,
            white_hand,
        }
    }

    /// 盤面。
    pub fn board(&self) -> &Board {
        &self.board
    }

    /// 手番。
    pub fn color(&self) -> Color {
        self.color
    }

    /// 先手の持ち駒。
    pub fn black_hand(&self) -> &Hand {
        &self.black_hand
    }

    /// 後手の持ち駒。
    pub fn white_hand(&self) -> &Hand {
        &self.white_hand
    }

    /// `color` の側の持ち駒を返す。
    pub fn hand(&self, color: Color) -> &Hand {
        match color {
            Color::Black => &self.black_hand,
            Color::White => &self.white_hand,
        }
    }

    fn hand_mut(&mut self, color: Color) -> &mut Hand {
        match color {
            Color::Black => &mut self.black_hand,
            Color::White => &mut self.white_hand,
        }
    }

    fn add_to_hand(&mut self, color: Color, kind: PieceType, n: i32) {
        if is_hand_piece_type(kind) {
            self.hand_mut(color).add(kind, n);
        }
    }

    /// 手番の側の玉に王手がかかっているなら真を返す。玉がなければ偽になる。
    pub fn is_checked(&self) -> bool {
        self.board
            .is_checked(self.color, PowerDetectionOption::default())
    }

    /// 移動元と移動先から、手番の側の成らない指し手を作る。
    ///
    /// 合法手かどうかは検査しない。移動元のマス目に駒がなければ `None` を返す。
    pub fn create_move(&self, from: MoveFrom, to: Square) -> Option<Move> {
        let piece_type = match from {
            MoveFrom::Square(square) => self.board.at(square)?.kind(),
            MoveFrom::Drop(kind) => kind,
        };
        let captured_piece_type = self.board.at(to).map(Piece::kind);
        Some(Move::new(
            from,
            to,
            false,
            self.color,
            piece_type,
            captured_piece_type,
        ))
    }

    /// USI の指し手から、手番の側の指し手を作る。
    ///
    /// 合法手かどうかは検査しない。読めない場合と、移動元のマス目に駒がない場合は `None` を返す。
    pub fn create_move_by_usi(&self, usi_move: &str) -> Option<Move> {
        let (from, to, promote) = parse_usi_move(usi_move)?;
        let created = self.create_move(from, to)?;
        Some(if promote {
            created.with_promote()
        } else {
            created
        })
    }

    /// `to` に利きのある、両者の駒のマス目を返す。
    pub fn list_attackers(&self, to: Square) -> Vec<Square> {
        self.board
            .list_non_empty_squares()
            .into_iter()
            .filter(|&from| self.is_movable(from, to))
            .collect()
    }

    /// `to` に利きのある、`piece` と同じ駒のマス目を返す。
    ///
    /// 動かすと玉が取られる駒も含む（R-RULE-001）。
    pub fn list_attackers_by_piece(&self, to: Square, piece: Piece) -> Vec<Square> {
        self.board
            .list_squares_by_piece(piece)
            .into_iter()
            .filter(|&from| self.is_movable(from, to))
            .collect()
    }

    /// 手番の側の合法手を返す。
    ///
    /// 千日手は考慮しない。盤の駒を動かす手、持ち駒を打つ手の順に並ぶ。
    pub fn list_legal_moves(&self) -> Vec<Move> {
        self.legal_moves().collect()
    }

    /// 手番の側が詰んでいるなら真を返す。
    pub fn is_checkmate(&self) -> bool {
        self.is_checked() && self.legal_moves().next().is_none()
    }

    pub(crate) fn has_legal_move(&self) -> bool {
        self.legal_moves().next().is_some()
    }

    fn legal_moves(&self) -> impl Iterator<Item = Move> + '_ {
        let king = self.board.find_king(self.color);
        let moving = self
            .board
            .list_squares_by_color(self.color)
            .into_iter()
            .flat_map(move |from| {
                self.destinations(from)
                    .into_iter()
                    .filter_map(move |to| self.create_move(MoveFrom::Square(from), to))
                    .flat_map(|unpromoted| [unpromoted, unpromoted.with_promote()])
            });
        let hand = self.hand(self.color);
        let dropping = HAND_PIECE_TYPES
            .into_iter()
            .filter(|&kind| hand.count(kind) > 0)
            .flat_map(move |kind| {
                Square::ALL
                    .into_iter()
                    .filter_map(move |to| self.create_move(MoveFrom::Drop(kind), to))
            });
        moving
            .chain(dropping)
            .filter(move |&played| self.is_valid_move_with_king(played, || king))
    }

    /// `from` の駒の利きがあるマス目を、[`Square::index`] の順に返す。
    fn destinations(&self, from: Square) -> Vec<Square> {
        let Some(piece) = self.board.at(from) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for &(direction, move_type) in movement_table(piece) {
            let (dx, dy) = DIRECTION_TO_DELTA_MAP[direction];
            let mut to = from.neighbor_by_offset(dx, dy);
            while to.is_valid() {
                found.push(to);
                if move_type == MoveType::Short || self.board.at(to).is_some() {
                    break;
                }
                to = to.neighbor_by_offset(dx, dy);
            }
        }
        found.sort_unstable_by_key(|square| square.index());
        found
    }

    /// 打ち歩詰めなら真を返す。歩を打つ手でなければ偽を返す。
    pub fn is_pawn_drop_mate(&self, played: Move) -> bool {
        if !matches!(played.from(), MoveFrom::Drop(_)) || played.piece_type() != PieceType::Pawn {
            return false;
        }
        let pawn_square = played.to();
        let king_square = pawn_square.neighbor(match played.color() {
            Color::Black => Direction::Up,
            Color::White => Direction::Down,
        });
        let Some(king) = self.board.at(king_square) else {
            return false;
        };
        if king.kind() != PieceType::King || king.color() == played.color() {
            return false;
        }
        let king_can_escape = movable_directions(king).into_iter().any(|direction| {
            let escape = king_square.neighbor(direction);
            escape.is_valid()
                && !self
                    .board
                    .at(escape)
                    .is_some_and(|piece| piece.color() == king.color())
                && !self.board.has_power(
                    escape,
                    played.color(),
                    PowerDetectionOption {
                        filled: Some(pawn_square),
                        ignore: None,
                    },
                )
        });
        if king_can_escape {
            return false;
        }
        let pawn_can_be_captured = self
            .board
            .list_squares_by_color(king.color())
            .into_iter()
            .any(|from| {
                from != king_square
                    && self.is_movable(from, pawn_square)
                    && !self.board.is_checked(
                        king.color(),
                        PowerDetectionOption {
                            filled: Some(pawn_square),
                            ignore: Some(from),
                        },
                    )
            });
        !pawn_can_be_captured
    }

    /// 手番の側の合法手なら真を返す。
    ///
    /// 千日手は考慮しない。手番の側の玉が盤になければ、王手の検査を省く。
    /// 玉または成った駒を打つ手は、持ち駒にあるかどうかを検査しない。
    pub fn is_valid_move(&self, played: Move) -> bool {
        self.is_valid_move_with_king(played, || self.board.find_king(self.color))
    }

    /// `king` は手番の側の玉のマス目を返す。合法手を列挙する間、玉を探し直さないように受け取る。
    fn is_valid_move_with_king(&self, played: Move, king: impl Fn() -> Option<Square>) -> bool {
        let to = played.to();
        match played.from() {
            MoveFrom::Square(from) => {
                let Some(target) = self.board.at(from) else {
                    return false;
                };
                if target.color() != self.color || target.kind() != played.piece_type() {
                    return false;
                }
                if !self.is_movable(from, to) {
                    return false;
                }
                let captured = self.board.at(to);
                if captured.is_some_and(|piece| piece.color() == self.color) {
                    return false;
                }
                // 盤の外は、駒がなくても、駒を取らない移動先とみなさない。
                let captures_nothing = captured.is_none() && (0..81).contains(&to.index());
                if captures_nothing != played.captured_piece_type().is_none() {
                    return false;
                }
                if let (Some(captured), Some(kind)) = (captured, played.captured_piece_type()) {
                    if captured.kind() != kind {
                        return false;
                    }
                }
                if played.promote() {
                    if !target.is_promotable() {
                        return false;
                    }
                    if !is_promotable_rank(self.color, from.rank())
                        && !is_promotable_rank(self.color, to.rank())
                    {
                        return false;
                    }
                } else if is_invalid_rank(self.color, target.kind(), to.rank()) {
                    return false;
                }
                let leaves_king_attacked = if played.piece_type() == PieceType::King {
                    self.board.has_power(
                        to,
                        reverse_color(self.color),
                        PowerDetectionOption {
                            filled: None,
                            ignore: Some(from),
                        },
                    )
                } else {
                    self.is_king_attacked(
                        king(),
                        PowerDetectionOption {
                            filled: Some(to),
                            ignore: Some(from),
                        },
                    )
                };
                !leaves_king_attacked
            }
            MoveFrom::Drop(kind) => {
                if played.promote() || played.color() != self.color {
                    return false;
                }
                if is_hand_piece_type(kind) && self.hand(self.color).count(kind) == 0 {
                    return false;
                }
                if self.board.at(to).is_some() {
                    return false;
                }
                if is_invalid_rank(self.color, kind, to.rank()) {
                    return false;
                }
                if kind == PieceType::Pawn && pawn_exists(self.color, &self.board, to.file()) {
                    return false;
                }
                if self.is_king_attacked(
                    king(),
                    PowerDetectionOption {
                        filled: Some(to),
                        ignore: None,
                    },
                ) {
                    return false;
                }
                !self.is_pawn_drop_mate(played)
            }
        }
    }

    fn is_king_attacked(&self, king: Option<Square>, option: PowerDetectionOption) -> bool {
        king.is_some_and(|king| {
            self.board
                .has_power(king, reverse_color(self.color), option)
        })
    }

    /// 指し手を指し、手番を相手に移す。指せたら真を返す。
    ///
    /// 合法手でなければ、局面を変えずに偽を返す。検査を省いた場合も、移動元に駒がなければ偽を返す。
    /// 移動元にある駒を動かすので、`played` の側と駒の種類は使わない。玉を取っても、持ち駒には加えない。
    pub fn do_move(&mut self, played: Move, option: DoMoveOption) -> bool {
        if !option.ignore_validation && !self.is_valid_move(played) {
            return false;
        }
        let to = played.to();
        match played.from() {
            MoveFrom::Square(from) => {
                let Some(target) = self.board.at(from) else {
                    return false;
                };
                let captured = self.board.at(to);
                self.board.remove(from);
                let moved = if played.promote() {
                    target.promoted()
                } else {
                    target
                };
                self.board.set(to, moved);
                if let Some(captured) = captured.filter(|piece| piece.kind() != PieceType::King) {
                    self.add_to_hand(self.color, captured.unpromoted().kind(), 1);
                }
            }
            MoveFrom::Drop(kind) => {
                self.add_to_hand(self.color, kind, -1);
                self.board.set(to, Piece::new(self.color, kind));
            }
        }
        self.color = reverse_color(self.color);
        true
    }

    /// [`Position::do_move`] で指した指し手を取り消し、手番を戻す。
    ///
    /// 直前に指した手かどうかは検査しない。別の手を渡すと、正しくない局面になる。
    pub fn undo_move(&mut self, played: Move) {
        self.color = reverse_color(self.color);
        let color = self.color;
        let to = played.to();
        match played.from() {
            MoveFrom::Square(from) => {
                self.board.set(from, Piece::new(color, played.piece_type()));
                match played.captured_piece_type() {
                    Some(kind) => {
                        let captured = Piece::new(reverse_color(color), kind);
                        self.board.set(to, captured);
                        if kind != PieceType::King {
                            self.add_to_hand(color, captured.unpromoted().kind(), -1);
                        }
                    }
                    None => {
                        self.board.remove(to);
                    }
                }
            }
            MoveFrom::Drop(kind) => {
                self.add_to_hand(color, kind, 1);
                self.board.remove(to);
            }
        }
    }

    /// 名前の付いた開始局面にする。
    pub fn reset(&mut self, kind: InitialPositionType) {
        self.reset_by_sfen(initial_position_type_to_sfen(kind));
    }

    /// 手数を 1 とした SFEN を返す。
    pub fn sfen(&self) -> String {
        self.sfen_with_next_ply(1)
    }

    /// 次に指す手の手数を付けた SFEN を返す。1 より小さい手数は 1 にする。
    pub fn sfen_with_next_ply(&self, next_ply: i32) -> String {
        let mut written = String::with_capacity(SFEN_CAPACITY);
        self.push_sfen_without_ply(&mut written);
        written.push(' ');
        match u8::try_from(next_ply.max(1)) {
            Ok(digit @ 1..=9) => written.push(char::from(b'0' + digit)),
            _ => {
                let _ = write!(written, "{}", next_ply.max(1));
            }
        }
        written
    }

    /// 手数の欄を省いた SFEN を返す。
    pub fn sfen_without_ply(&self) -> String {
        let mut written = String::with_capacity(SFEN_CAPACITY);
        self.push_sfen_without_ply(&mut written);
        written
    }

    fn push_sfen_without_ply(&self, out: &mut String) {
        self.board.push_sfen(out);
        out.push(' ');
        out.push_str(color_to_sfen(self.color));
        out.push(' ');
        Hand::push_sfen(&self.black_hand, &self.white_hand, out);
    }

    /// SFEN の局面にする。読めなければ、局面を変えずに偽を返す。
    pub fn reset_by_sfen(&mut self, sfen: &str) -> bool {
        match Self::parse_sfen(sfen) {
            Ok(position) => {
                *self = position;
                true
            }
            Err(_) => false,
        }
    }

    /// SFEN として読めるなら真を返す。
    pub fn is_valid_sfen(sfen: &str) -> bool {
        Self::parse_sfen(sfen).is_ok()
    }

    /// SFEN を読む。読めなければ `None` を返す。
    pub fn from_sfen(sfen: &str) -> Option<Self> {
        Self::parse_sfen(sfen).ok()
    }

    /// SFEN を読む。
    ///
    /// 先頭の `sfen ` と、手数の欄は省略できる。手数の値は使わず、数字を含むことだけを検査する。
    /// 駒の枚数と、規則に反しているかどうかは検査しない。
    ///
    /// # Errors
    ///
    /// 欄の数、手番、手数、盤面、持ち駒の順に検査し、最初に見つかった理由を返す。
    pub fn parse_sfen(sfen: &str) -> Result<Self, InvalidSfenError> {
        let body = sfen.strip_prefix("sfen ").unwrap_or(sfen);
        let field_count = || InvalidSfenError::FieldCount(body.split(' ').count());
        let mut taken = [""; 4];
        let mut count = 0;
        for field in body.split(' ') {
            *taken.get_mut(count).ok_or_else(field_count)? = field;
            count += 1;
        }
        let (board, color, hand, ply) = match *taken.get(..count).unwrap_or_default() {
            [board, color, hand] => (board, color, hand, None),
            [board, color, hand, ply] => (board, color, hand, Some(ply)),
            _ => return Err(field_count()),
        };
        if !is_valid_sfen_color(color) {
            return Err(InvalidSfenError::InvalidColor(color.to_owned()));
        }
        if let Some(ply) = ply.filter(|ply| !ply.bytes().any(|byte| byte.is_ascii_digit())) {
            return Err(InvalidSfenError::InvalidPly(ply.to_owned()));
        }
        let board = Board::parse_sfen(board)?;
        let (black_hand, white_hand) = Hand::parse_valid_sfen(hand)?;
        Ok(Self {
            board,
            color: parse_sfen_color(color),
            black_hand,
            white_hand,
        })
    }

    /// `from` の駒の利きが `to` にあるなら真を返す。`to` にある駒の側は検査しない。
    fn is_movable(&self, from: Square, to: Square) -> bool {
        let Some((direction, distance)) = vector_to_direction_and_distance(
            to.x().wrapping_sub(from.x()),
            to.y().wrapping_sub(from.y()),
        ) else {
            return false;
        };
        let Some(piece) = self.board.at(from) else {
            return false;
        };
        match resolve_move_type(piece, direction) {
            None => false,
            Some(MoveType::Short) => distance == 1,
            Some(MoveType::Long) => {
                let (dx, dy) = DIRECTION_TO_DELTA_MAP[direction];
                let mut square = from.neighbor_by_offset(dx, dy);
                while square.is_valid() {
                    if square == to {
                        return true;
                    }
                    if self.board.at(square).is_some() {
                        return false;
                    }
                    square = square.neighbor_by_offset(dx, dy);
                }
                false
            }
        }
    }
}

/// 駒の種類ごとの枚数。`counts[PieceType::Pawn]` で引く。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PieceCounts {
    counts: [i32; 14],
}

impl Index<PieceType> for PieceCounts {
    type Output = i32;

    // `PieceType` は 14 種類で、配列の長さと等しい。
    #[allow(clippy::indexing_slicing)]
    fn index(&self, kind: PieceType) -> &i32 {
        &self.counts[kind as usize]
    }
}

/// 盤面と両者の持ち駒にある駒を、種類ごとに数える。
// `PieceType` は 14 種類で、配列の長さと等しい。
#[allow(clippy::indexing_slicing)]
pub fn count_existing_pieces(position: &Position) -> PieceCounts {
    let mut counts = position.board().count_pieces_by_kind();
    for hand in [position.black_hand(), position.white_hand()] {
        for (kind, n) in hand.iter() {
            counts[kind as usize] = counts[kind as usize].wrapping_add(n);
        }
    }
    PieceCounts { counts }
}

/// 将棋の駒 40 枚のうち、局面にない駒を、成る前の種類ごとに数える。局面の駒が多すぎる種類は負になる。
// `PieceType` は 14 種類で、配列の長さと等しい。
#[allow(clippy::indexing_slicing)]
pub fn count_not_existing_pieces(position: &Position) -> PieceCounts {
    let existing = count_existing_pieces(position);
    let missing = |full: i32, kind: PieceType, promoted: Option<PieceType>| {
        let promoted = promoted.map_or(0, |promoted| existing[promoted]);
        full.wrapping_sub(existing[kind]).wrapping_sub(promoted)
    };
    let mut counts = [0_i32; 14];
    for (kind, full, promoted) in [
        (PieceType::Pawn, 18, Some(PieceType::PromPawn)),
        (PieceType::Lance, 4, Some(PieceType::PromLance)),
        (PieceType::Knight, 4, Some(PieceType::PromKnight)),
        (PieceType::Silver, 4, Some(PieceType::PromSilver)),
        (PieceType::Gold, 4, None),
        (PieceType::Bishop, 2, Some(PieceType::Horse)),
        (PieceType::Rook, 2, Some(PieceType::Dragon)),
        (PieceType::King, 2, None),
    ] {
        counts[kind as usize] = missing(full, kind, promoted);
    }
    PieceCounts { counts }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_king_can_be_dropped_from_an_empty_hand_and_the_hand_is_unchanged() {
        let mut position = Position::from_sfen("4k4/9/9/9/9/9/9/9/9 b - 1").unwrap();
        let dropped = position
            .create_move(MoveFrom::Drop(PieceType::King), Square::new(5, 9))
            .unwrap();
        assert!(position.do_move(dropped, DoMoveOption::default()));
        assert_eq!(position.sfen(), "4k4/9/9/9/9/9/9/9/4K4 w - 1");
        assert_eq!(position.black_hand(), &Hand::new());
        position.undo_move(dropped);
        assert_eq!(
            position,
            Position::from_sfen("4k4/9/9/9/9/9/9/9/9 b - 1").unwrap()
        );
    }

    /// SFEN は負の枚数を書かないため、`hand` の枚数を直接調べる。
    #[test]
    fn undoing_a_capture_that_did_not_happen_makes_the_hand_negative() {
        let mut position = Position::from_sfen("4k4/9/9/9/9/9/9/9/4K4 b - 1").unwrap();
        let played = Move::new(
            MoveFrom::Square(Square::new(5, 9)),
            Square::new(5, 8),
            false,
            Color::Black,
            PieceType::King,
            Some(PieceType::PromPawn),
        );
        let forced = DoMoveOption {
            ignore_validation: true,
        };
        assert!(position.do_move(played, forced));
        position.undo_move(played);
        assert_eq!(position.sfen(), "4k4/9/9/9/9/9/9/4+p4/4K4 b - 1");
        assert_eq!(
            position.black_hand().iter().next(),
            Some((PieceType::Pawn, -1))
        );
    }

    #[test]
    fn extreme_values_do_not_panic() {
        let position = Position::new();
        assert_eq!(position.sfen_with_next_ply(i32::MIN), position.sfen());
        let far = Square::new(i32::MAX, i32::MIN);
        assert!(!position
            .board()
            .has_power(far, Color::Black, PowerDetectionOption::default()));
        let leaving = Move::new(
            MoveFrom::Square(Square::new(5, 9)),
            far,
            true,
            Color::Black,
            PieceType::King,
            None,
        );
        assert!(!position.is_valid_move(leaving));
        assert!(!position.is_pawn_drop_mate(Move::new(
            MoveFrom::Drop(PieceType::Pawn),
            far,
            false,
            Color::Black,
            PieceType::Pawn,
            None
        )));
        assert!(position.list_attackers(far).is_empty());
        assert!(position
            .list_attackers_by_piece(far, Piece::new(Color::Black, PieceType::King))
            .is_empty());
    }

    #[test]
    fn attackers_of_both_colors_are_listed_and_a_blocked_long_piece_is_not() {
        let position = Position::from_sfen("4k4/9/9/9/4l4/R1P5R/4G4/9/4K4 b - 1").unwrap();
        let to = Square::new(5, 6);
        assert_eq!(
            position.list_attackers(to),
            [Square::new(5, 5), Square::new(1, 6), Square::new(5, 7)]
        );
        assert_eq!(
            position.list_attackers_by_piece(to, Piece::new(Color::Black, PieceType::Rook)),
            [Square::new(1, 6)]
        );
    }

    #[test]
    fn the_sfen_without_ply_is_the_sfen_before_its_ply() {
        let position = Position::from_sfen(
            "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w 2P3p 31",
        )
        .expect("読める");
        assert_eq!(
            position.sfen_without_ply(),
            "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w 2P3p"
        );
        assert_eq!(
            position.sfen_with_next_ply(123),
            format!("{} 123", position.sfen_without_ply())
        );
    }

    #[test]
    fn the_fields_of_an_sfen_are_counted_with_the_leading_sfen() {
        let board = "4k4/9/9/9/9/9/9/9/4K4";
        for (sfen, read) in [
            (format!("{board} b -"), true),
            (format!("{board} b - 1"), true),
            (format!("sfen {board} b -"), true),
            (format!("sfen {board} b - 1"), true),
            (format!("sfen {board} b - 1 2"), false),
            (format!("{board} b - 1 2"), false),
            (format!("{board} b"), false),
            (format!("{board}  b -"), false),
            (format!("{board} b - x"), false),
            (format!("{board} x -"), false),
        ] {
            assert_eq!(Position::is_valid_sfen(&sfen), read, "{sfen}");
        }
    }

    fn reason(sfen: &str) -> InvalidSfenError {
        Position::parse_sfen(sfen).expect_err(sfen)
    }

    const EMPTY_RANKS: &str = "9/9/9/9/9/9/9/9";

    #[test]
    fn an_sfen_with_the_wrong_number_of_fields_is_refused_with_the_count() {
        let board = "4k4/9/9/9/9/9/9/9/4K4";
        assert_eq!(reason(""), InvalidSfenError::FieldCount(1));
        assert_eq!(
            reason(&format!("{board} b")),
            InvalidSfenError::FieldCount(2)
        );
        assert_eq!(
            reason(&format!("{board}  b -")),
            InvalidSfenError::InvalidColor(String::new())
        );
        assert_eq!(
            reason(&format!("{board} b - 1 2")),
            InvalidSfenError::FieldCount(5)
        );
        assert_eq!(
            reason(&format!("sfen {board} b - 1 2 3")),
            InvalidSfenError::FieldCount(6)
        );
        assert_eq!(
            reason(&format!("sfen {board} b")),
            InvalidSfenError::FieldCount(2)
        );
    }

    #[test]
    fn an_sfen_whose_side_to_move_is_not_b_or_w_is_refused_with_the_field() {
        assert_eq!(
            reason(&format!("{EMPTY_RANKS}/9 B - 1")),
            InvalidSfenError::InvalidColor("B".to_owned())
        );
        assert_eq!(
            reason(&format!("{EMPTY_RANKS}/9 - 1")),
            InvalidSfenError::InvalidColor("-".to_owned())
        );
    }

    #[test]
    fn an_sfen_whose_ply_has_no_digit_is_refused_with_the_field() {
        assert_eq!(
            reason(&format!("{EMPTY_RANKS}/9 b - x")),
            InvalidSfenError::InvalidPly("x".to_owned())
        );
        assert_eq!(
            reason(&format!("{EMPTY_RANKS}/9 b - ")),
            InvalidSfenError::InvalidPly(String::new())
        );
    }

    #[test]
    fn a_board_without_nine_ranks_is_refused_with_the_number_of_ranks() {
        assert_eq!(
            reason(&format!("{EMPTY_RANKS} b - 1")),
            InvalidSfenError::RankCount(8)
        );
        assert_eq!(
            reason(&format!("{EMPTY_RANKS}/9/9/9 b - 1")),
            InvalidSfenError::RankCount(11)
        );
        assert_eq!(
            reason(&format!("{EMPTY_RANKS}/9/ b - 1")),
            InvalidSfenError::RankCount(10)
        );
    }

    #[test]
    fn a_rank_without_nine_squares_is_refused_with_the_rank() {
        assert_eq!(
            reason("8/9/9/9/9/9/9/9/9 b - 1"),
            InvalidSfenError::RankLength(1)
        );
        assert_eq!(
            reason("9/4K5/9/9/9/9/9/9/9 b - 1"),
            InvalidSfenError::RankLength(2)
        );
        assert_eq!(
            reason("9/9/9K/9/9/9/9/9/9 b - 1"),
            InvalidSfenError::RankLength(3)
        );
        assert_eq!(
            reason("9/9/9/9/9/9/9/9/8 b - 1"),
            InvalidSfenError::RankLength(9)
        );
    }

    #[test]
    fn a_letter_that_is_not_a_piece_is_refused_with_the_letter_and_its_plus() {
        for (rank, written) in [
            ("x8", "x"),
            ("0P8", "0"),
            ("+G8", "+G"),
            ("+K8", "+K"),
            ("8+", "+/"),
            ("８", "８"),
            ("+８8", "+８"),
            ("\u{0}8", "\u{0}"),
        ] {
            assert_eq!(
                reason(&format!("{rank}/{EMPTY_RANKS} b - 1")),
                InvalidSfenError::InvalidPiece(written.to_owned()),
                "{rank}"
            );
        }
        assert_eq!(
            reason(&format!("{EMPTY_RANKS}/8+ b - 1")),
            InvalidSfenError::InvalidPiece("+".to_owned())
        );
    }

    #[test]
    fn unreadable_pieces_in_hand_are_refused_with_the_part_up_to_the_next_piece() {
        for (hand, unread) in [
            ("x2P", "x2P"),
            ("123P", "123P"),
            ("P2", "2"),
            ("2", "2"),
            ("-P", "-P"),
            ("Px", "x"),
            ("K", "K"),
            ("", ""),
        ] {
            assert_eq!(
                reason(&format!("{EMPTY_RANKS}/9 b {hand} 1")),
                InvalidSfenError::InvalidHand(unread.to_owned()),
                "{hand}"
            );
        }
    }

    #[test]
    fn the_reason_shows_at_most_32_characters_of_the_input() {
        let long = "x".repeat(33);
        assert_eq!(
            reason(&format!("{EMPTY_RANKS}/9 b - {long}")).to_string(),
            format!("Invalid SFEN: invalid move number {:?}…", "x".repeat(32))
        );
        let exact = "x".repeat(32);
        assert_eq!(
            reason(&format!("{EMPTY_RANKS}/9 b - {exact}")).to_string(),
            format!("Invalid SFEN: invalid move number {exact:?}")
        );
        assert_eq!(
            reason("x8/9/9/9/9/9/9/9/9 b - 1").to_string(),
            r#"Invalid SFEN: invalid piece "x""#
        );
        assert_eq!(
            reason("9/9 b - 1").to_string(),
            "Invalid SFEN: expected 9 ranks, found 2"
        );
        let controls = "\u{1}".repeat(100);
        let shown = reason(&format!("{EMPTY_RANKS}/9 b - {controls}")).to_string();
        assert_eq!(
            shown,
            format!(
                "Invalid SFEN: invalid move number \"{}\\u\"…",
                "\\u{1}".repeat(6)
            )
        );
    }

    #[test]
    fn the_first_unreadable_field_is_the_reason() {
        assert_eq!(
            reason("x/9 y z w"),
            InvalidSfenError::InvalidColor("y".to_owned())
        );
        assert_eq!(
            reason("x/9 b z w"),
            InvalidSfenError::InvalidPly("w".to_owned())
        );
        assert_eq!(
            reason("x/9 b z 1"),
            InvalidSfenError::InvalidPiece("x".to_owned())
        );
    }
}
