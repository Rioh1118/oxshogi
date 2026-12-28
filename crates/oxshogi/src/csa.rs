//! CSA 形式の読み書き。

mod evaluation;
mod export;

pub use evaluation::{format_csa_evaluation, parse_csa_evaluation, parse_csa_pv, CsaEvaluation};
pub use export::{export_csa, format_csa_move, CsaExportOptions, CsaV3Encoding, CsaV3Options};

use std::error::Error;
use std::fmt;

use crate::board::Board;
use crate::color::Color;
use crate::errors::{
    InvalidLineError, InvalidMoveError, InvalidPieceNameError, InvalidTurnError,
    PieceNotExistsError, SkippedLine,
};
use crate::hand::Hand;
use crate::helpers::string::{is_js_space, push_line, split_lines};
use crate::moves::{
    any_special_move, special_move, Move, MoveFrom, MoveOrSpecialMove, SpecialMove, SpecialMoveType,
};
use crate::piece::{Piece, PieceType, HAND_PIECE_TYPES};
use crate::position::{count_not_existing_pieces, DoMoveOption, InitialPositionSfen, Position};
use crate::record::{ImportedRecord, NodeId, Record, RecordMetadata, RecordMetadataKey};
use crate::square::Square;

/// CSA の終局の語（`%` を除く）を特殊な指し手にする。
///
/// `color` はその局面の手番。`±ILLEGAL_ACTION` が反則勝ちか反則負けかを決めるために使う。
/// 知らない語は、その語を名前とする特殊な指し手にする。
pub fn special_move_by_name(name: &str, color: Color) -> SpecialMove {
    use SpecialMoveType as Type;
    let kind = match name {
        "CHUDAN" => Type::Interrupt,
        "TORYO" => Type::Resign,
        "MAX_MOVES" => Type::MaxMoves,
        "JISHOGI" => Type::Impass,
        "HIKIWAKE" => Type::Draw,
        "SENNICHITE" => Type::RepetitionDraw,
        "TSUMI" => Type::Mate,
        "FUZUMI" => Type::NoMate,
        "TIME_UP" => Type::Timeout,
        "ILLEGAL_MOVE" => Type::FoulLose,
        "+ILLEGAL_ACTION" if color == Color::Black => Type::FoulLose,
        "+ILLEGAL_ACTION" => Type::FoulWin,
        "-ILLEGAL_ACTION" if color == Color::White => Type::FoulLose,
        "-ILLEGAL_ACTION" => Type::FoulWin,
        "KACHI" => Type::EnteringOfKing,
        _ => return any_special_move(name).into(),
    };
    special_move(kind).into()
}

/// 特殊な指し手に対応する CSA の語（`%` を除く）を返す。`color` はその局面の手番。
///
/// CSA に対応する語がなければ `None` を返す。
pub fn csa_special_move_name(special: &SpecialMove, color: Color) -> Option<&'static str> {
    use SpecialMoveType as Type;
    let SpecialMove::Predefined(predefined) = special else {
        return None;
    };
    let name = match predefined.kind() {
        Type::Interrupt => "CHUDAN",
        Type::Resign => "TORYO",
        Type::MaxMoves => "MAX_MOVES",
        Type::Impass => "JISHOGI",
        Type::Draw => "HIKIWAKE",
        Type::RepetitionDraw => "SENNICHITE",
        Type::Mate => "TSUMI",
        Type::NoMate => "FUZUMI",
        Type::Timeout => "TIME_UP",
        Type::FoulLose => "ILLEGAL_MOVE",
        Type::FoulWin if color == Color::Black => "-ILLEGAL_ACTION",
        Type::FoulWin => "+ILLEGAL_ACTION",
        Type::EnteringOfKing => "KACHI",
        Type::Start | Type::WinByDefault | Type::LoseByDefault | Type::Try => return None,
    };
    Some(name)
}

/// CSA の1手を読めない理由。各エラーは、読めなかった指し手の全体を持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidCsaMoveError {
    /// 先頭の `+` か `-` が、局面の手番と異なる。
    Turn(InvalidTurnError),
    /// 駒の名前が CSA の名前ではない。
    PieceName(InvalidPieceNameError),
    /// 移動元に駒がない。または、筋か段が数字ではない。
    Move(InvalidMoveError),
    /// 移動元の駒が、指し手の駒と異なる。成る前の駒とも異なる。
    PieceNotExists(PieceNotExistsError),
}

impl fmt::Display for InvalidCsaMoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let error: &dyn fmt::Display = match self {
            Self::Turn(error) => error,
            Self::PieceName(error) => error,
            Self::Move(error) => error,
            Self::PieceNotExists(error) => error,
        };
        error.fmt(f)
    }
}

impl Error for InvalidCsaMoveError {}

/// CSA の読み込みエラー。
///
/// `Display` は理由だけを書き、行番号は書かない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidCsaError {
    /// エラーになった行の番号。1 から数える。
    pub line_number: usize,
    /// エラーの理由。
    pub reason: InvalidCsaReason,
}

/// [`InvalidCsaError`] の理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidCsaReason {
    /// 手番の行（`+`、`-`）より前に、指し手、特殊な指し手、消費時間のどれかがある。
    Line(InvalidLineError),
    /// 開始局面か指し手の駒の名前が、CSA の名前ではない。
    PieceName(InvalidPieceNameError),
    /// 指し手の先頭の `+` か `-` が、局面の手番と異なる。
    Turn(InvalidTurnError),
    /// 指し手の移動元に駒がない。
    Move(InvalidMoveError),
    /// 指し手の移動元の駒が、指し手の駒と異なる。成る前の駒とも異なる。
    PieceNotExists(PieceNotExistsError),
}

impl From<InvalidCsaMoveError> for InvalidCsaReason {
    fn from(error: InvalidCsaMoveError) -> Self {
        match error {
            InvalidCsaMoveError::Turn(error) => Self::Turn(error),
            InvalidCsaMoveError::PieceName(error) => Self::PieceName(error),
            InvalidCsaMoveError::Move(error) => Self::Move(error),
            InvalidCsaMoveError::PieceNotExists(error) => Self::PieceNotExists(error),
        }
    }
}

impl fmt::Display for InvalidCsaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let error: &dyn fmt::Display = match &self.reason {
            InvalidCsaReason::Line(error) => error,
            InvalidCsaReason::PieceName(error) => error,
            InvalidCsaReason::Turn(error) => error,
            InvalidCsaReason::Move(error) => error,
            InvalidCsaReason::PieceNotExists(error) => error,
        };
        error.fmt(f)
    }
}

impl Error for InvalidCsaError {}

/// CSA の1手（`+7776FU`）を、`position` の指し手として読む。
///
/// 決まった位置の文字だけを読み、8文字目以降は無視する。筋と段の空白は 0 とみなす。合法手かどうかは検査しない。
///
/// # Errors
///
/// 手番が異なる、駒の名前を読めない、移動元の駒が異なる、筋か段が数字でない場合に [`InvalidCsaMoveError`] を返す。
pub fn parse_csa_move(position: &Position, line: &str) -> Result<Move, InvalidCsaMoveError> {
    let units: Vec<u16> = line.encode_utf16().collect();
    let color = if units.first() == Some(&u16::from(b'+')) {
        Color::Black
    } else {
        Color::White
    };
    if color != position.color() {
        return Err(InvalidCsaMoveError::Turn(InvalidTurnError::new(line)));
    }
    let coordinate = |index: usize| units.get(index).copied().and_then(js_number_of_unit);
    let Some(piece_type) = units
        .get(5..7)
        .and_then(|name| String::from_utf16(name).ok())
        .and_then(|name| csa_piece_type(&name))
    else {
        return Err(InvalidCsaMoveError::PieceName(InvalidPieceNameError::new(
            line,
        )));
    };
    let invalid_move = || InvalidCsaMoveError::Move(InvalidMoveError::new(line));
    let from = match (coordinate(1), coordinate(2)) {
        (Some(0), Some(0)) => MoveFrom::Drop(piece_type),
        (Some(file), Some(rank)) => MoveFrom::Square(Square::new(file, rank)),
        _ => return Err(invalid_move()),
    };
    let to = match (coordinate(3), coordinate(4)) {
        (Some(file), Some(rank)) => Some(Square::new(file, rank)),
        _ => None,
    };
    let mut played = position
        // 移動先を読めなくても、移動元のエラーを先に返す。
        .create_move(from, to.unwrap_or(Square::new(0, 0)))
        .ok_or_else(invalid_move)?;
    if let MoveFrom::Square(square) = from {
        let Some(base) = position.board().at(square) else {
            return Err(InvalidCsaMoveError::PieceNotExists(
                PieceNotExistsError::new(line),
            ));
        };
        if base.kind() != piece_type {
            if base.promoted().kind() != piece_type {
                return Err(InvalidCsaMoveError::PieceNotExists(
                    PieceNotExistsError::new(line),
                ));
            }
            played = played.with_promote();
        }
    }
    if to.is_none() {
        return Err(invalid_move());
    }
    Ok(played)
}

/// CSA を棋譜として読む。
///
/// 合法手かどうかは検査しない。複数の対局があれば、最初の対局だけを読む。終局の後の指し手は、その終局の分岐にする。
///
/// 次の行は `skipped_lines` に入れる。
///
/// - 種類の分からない行と、後ろに余分な文字がある行
/// - `'*` で始まらないコメントと、`'*` だけの行。1行目の `'CSA encoding=` は除く
/// - 手番の行より後にある、見出しと開始局面。これらは棋譜に反映しない
/// - 2つ目以降の対局
///
/// # Errors
///
/// 手番の行より前に指し手、特殊な指し手、消費時間のどれかがある場合と、駒の名前か指し手を読めない場合に [`InvalidCsaError`] を返す。
pub fn import_csa(data: &str) -> Result<ImportedRecord, InvalidCsaError> {
    let (first_game, later_games) = split_off_later_games(data);
    let mut reader = Reader::new();
    for (index, line) in split_lines(first_game).enumerate() {
        reader
            .read_line(index + 1, line)
            .map_err(|reason| InvalidCsaError {
                line_number: index + 1,
                reason,
            })?;
    }
    if let Some((first_line_number, later_games)) = later_games {
        for (offset, line) in split_lines(later_games).enumerate() {
            if !is_blank(line) {
                reader.skip(first_line_number + offset, line);
            }
        }
    }
    Ok(reader.finish())
}

/// R-RULE-002: 記録された指し手は、合法手かどうかを検査せずに指す。
const FORCED: DoMoveOption = DoMoveOption {
    ignore_validation: true,
};

/// 対局を区切る `/` の行で分け、最初の対局と、残りの行番号と文字列を返す。
fn split_off_later_games(data: &str) -> (&str, Option<(usize, &str)>) {
    for (newline, _) in data.match_indices("\n/") {
        let after = &data[newline + 2..];
        let later = if after.is_empty() {
            ""
        } else if let Some(rest) = after
            .strip_prefix("\r\n")
            .or_else(|| after.strip_prefix('\n'))
        {
            rest
        } else {
            continue;
        };
        let cut = if data[..newline].ends_with('\r') {
            newline - 1
        } else {
            newline
        };
        let separator_line_number = data[..=newline].matches('\n').count() + 1;
        return (&data[..cut], Some((separator_line_number + 1, later)));
    }
    (data, None)
}

fn is_blank(statement: &str) -> bool {
    statement.chars().all(is_js_space)
}

/// UTF-16 の1単位を、JavaScript の `Number` と同じ規則で1桁の数にする。空白は 0 になる。
fn js_number_of_unit(unit: u16) -> Option<i32> {
    let c = char::from_u32(u32::from(unit))?;
    if let Some(digit) = c.to_digit(10).filter(|_| c.is_ascii_digit()) {
        return i32::try_from(digit).ok();
    }
    is_js_space(c).then_some(0)
}

fn csa_piece_type(name: &str) -> Option<PieceType> {
    let kind = match name {
        "FU" => PieceType::Pawn,
        "KY" => PieceType::Lance,
        "KE" => PieceType::Knight,
        "GI" => PieceType::Silver,
        "KI" => PieceType::Gold,
        "KA" => PieceType::Bishop,
        "HI" => PieceType::Rook,
        "OU" => PieceType::King,
        "TO" => PieceType::PromPawn,
        "NY" => PieceType::PromLance,
        "NK" => PieceType::PromKnight,
        "NG" => PieceType::PromSilver,
        "UM" => PieceType::Horse,
        "RY" => PieceType::Dragon,
        _ => return None,
    };
    Some(kind)
}

fn csa_to_metadata_key(key: &str) -> Option<RecordMetadataKey> {
    let standard = match key {
        // 書き出すときは棋戦を優先して `$EVENT` に書く。
        "EVENT" => RecordMetadataKey::Tournament,
        "SITE" => RecordMetadataKey::Place,
        "START_TIME" => RecordMetadataKey::StartDatetime,
        "END_TIME" => RecordMetadataKey::EndDatetime,
        "TIME_LIMIT" | "TIME" => RecordMetadataKey::TimeLimit,
        "TIME+" => RecordMetadataKey::BlackTimeLimit,
        "TIME-" => RecordMetadataKey::WhiteTimeLimit,
        "OPENING" => RecordMetadataKey::Strategy,
        "MAX_MOVES" => RecordMetadataKey::MaxMoves,
        "JISHOGI" => RecordMetadataKey::Jishogi,
        "NOTE" => RecordMetadataKey::Note,
        _ => return None,
    };
    Some(standard)
}

enum Statement<'a> {
    Version,
    ExtendedComment(&'a str),
    Comment,
    BlackName(&'a str),
    WhiteName(&'a str),
    Metadata { key: &'a str, value: &'a str },
    Handicap,
    Rank,
    Pieces,
    FirstTurn(Color),
    Move,
    SpecialMove(&'a str),
    Elapsed(&'a str),
}

impl Statement<'_> {
    /// 見出しか開始局面なら真を返す。
    fn is_header(&self) -> bool {
        matches!(
            self,
            Self::Version
                | Self::BlackName(_)
                | Self::WhiteName(_)
                | Self::Metadata { .. }
                | Self::Handicap
                | Self::Rank
                | Self::Pieces
                | Self::FirstTurn(_)
        )
    }

    /// 手番の行より後にだけ書ける文なら真を返す。
    fn is_in_move_section(&self) -> bool {
        matches!(self, Self::Move | Self::SpecialMove(_) | Self::Elapsed(_))
    }
}

/// 1行を `,` で文に分ける。コメント、対局者名、見出しの行は分けない。
fn split_statements(line: &str) -> Vec<&str> {
    if line.starts_with(['\'', 'N', '$']) {
        vec![line]
    } else {
        line.split(',').collect()
    }
}

fn parse_statement(statement: &str) -> Option<Statement<'_>> {
    let bytes = statement.as_bytes();
    if statement.starts_with('V') {
        return Some(Statement::Version);
    }
    if let Some(text) = statement
        .strip_prefix("'*")
        .filter(|text| is_js_dot_plus(text))
    {
        return Some(Statement::ExtendedComment(text));
    }
    if statement.strip_prefix('\'').is_some_and(is_js_dot_plus) {
        return Some(Statement::Comment);
    }
    if let Some(name) = statement
        .strip_prefix("N+")
        .filter(|name| is_js_dot_plus(name))
    {
        return Some(Statement::BlackName(name));
    }
    if let Some(name) = statement
        .strip_prefix("N-")
        .filter(|name| is_js_dot_plus(name))
    {
        return Some(Statement::WhiteName(name));
    }
    if let Some((key, value)) = statement
        .strip_prefix('$')
        .and_then(|rest| rest.split_once(':'))
    {
        if !key.is_empty() && is_js_dot_plus(value) {
            return Some(Statement::Metadata { key, value });
        }
    }
    if let Some(rest) = statement.strip_prefix("PI") {
        if rest.len() % 4 == 0
            && rest.as_bytes().chunks(4).all(|chunk| {
                matches!(chunk, [file, rank, a, b]
                    if is_nonzero_digit(*file) && is_nonzero_digit(*rank)
                        && a.is_ascii_uppercase() && b.is_ascii_uppercase())
            })
        {
            return Some(Statement::Handicap);
        }
    }
    if let [b'P', rank, cells @ ..] = bytes {
        if is_nonzero_digit(*rank) && matches_rank_cells(cells, 9) {
            return Some(Statement::Rank);
        }
    }
    if statement.starts_with("P+") || statement.starts_with("P-") {
        return Some(Statement::Pieces);
    }
    match statement {
        "+" => return Some(Statement::FirstTurn(Color::Black)),
        "-" => return Some(Statement::FirstTurn(Color::White)),
        _ => {}
    }
    if let [b'+' | b'-', a, b, c, d, e, f, ..] = bytes {
        if [a, b, c, d].iter().all(|digit| digit.is_ascii_digit())
            && e.is_ascii_uppercase()
            && f.is_ascii_uppercase()
        {
            return Some(Statement::Move);
        }
    }
    if let [b'%', first, ..] = bytes {
        if matches!(first, b'-' | b'+' | b'_') || first.is_ascii_uppercase() {
            return Some(Statement::SpecialMove(
                statement.get(1..).unwrap_or_default(),
            ));
        }
    }
    if let Some(rest) = statement.strip_prefix('T') {
        let integer = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if integer > 0 {
            let seconds = match rest[integer..].strip_prefix('.') {
                Some(fraction) => {
                    let digits = fraction.len()
                        - fraction
                            .trim_start_matches(|c: char| c.is_ascii_digit())
                            .len();
                    &rest[..integer + 1 + digits]
                }
                None => &rest[..integer],
            };
            return Some(Statement::Elapsed(seconds));
        }
    }
    None
}

/// 正規表現 `^.+$` に一致すれば真を返す。
fn is_js_dot_plus(text: &str) -> bool {
    !text.is_empty() && !text.contains(['\n', '\r', '\u{2028}', '\u{2029}'])
}

fn is_nonzero_digit(byte: u8) -> bool {
    (b'1'..=b'9').contains(&byte)
}

/// 正規表現 `^( \* ?|[-+][A-Z][A-Z]){count}$` に一致すれば真を返す。
fn matches_rank_cells(cells: &[u8], count: usize) -> bool {
    if count == 0 {
        return cells.is_empty();
    }
    match cells {
        [b' ', b'*', rest @ ..] => {
            rest.strip_prefix(b" ")
                .is_some_and(|rest| matches_rank_cells(rest, count - 1))
                || matches_rank_cells(rest, count - 1)
        }
        [b'+' | b'-', a, b, rest @ ..] if a.is_ascii_uppercase() && b.is_ascii_uppercase() => {
            matches_rank_cells(rest, count - 1)
        }
        _ => false,
    }
}

/// 範囲を文字列の長さに収めて切り出す。
fn ascii_slice(text: &str, begin: usize, end: usize) -> &str {
    let end = end.min(text.len());
    text.get(begin.min(end)..end).unwrap_or_default()
}

struct Reader {
    metadata: RecordMetadata,
    board: Board,
    color: Color,
    black_hand: Hand,
    white_hand: Hand,
    pre_move_comment: String,
    /// 手番の行で作る。
    moves: Option<MoveSection>,
    skipped_lines: Vec<SkippedLine>,
}

impl Reader {
    fn new() -> Self {
        let mut reader = Self {
            metadata: RecordMetadata::new(),
            board: Board::new(),
            color: Color::Black,
            black_hand: Hand::new(),
            white_hand: Hand::new(),
            pre_move_comment: String::new(),
            moves: None,
            skipped_lines: Vec::new(),
        };
        reader.reset_position(InitialPositionSfen::EMPTY);
        reader
    }

    fn reset_position(&mut self, sfen: &str) {
        if let Some(position) = Position::from_sfen(sfen) {
            self.board = position.board().clone();
            self.color = position.color();
            self.black_hand = position.black_hand().clone();
            self.white_hand = position.white_hand().clone();
        }
    }

    fn start_position(&self) -> Position {
        Position::from_parts(
            self.board.clone(),
            self.color,
            self.black_hand.clone(),
            self.white_hand.clone(),
        )
    }

    fn read_line(&mut self, line_number: usize, line: &str) -> Result<(), InvalidCsaReason> {
        let mut skipped = false;
        for statement in split_statements(line) {
            let Some(parsed) = parse_statement(statement) else {
                skipped |= !is_blank(statement);
                continue;
            };
            if parsed.is_in_move_section() && self.moves.is_none() {
                return Err(InvalidCsaReason::Line(InvalidLineError::new(statement)));
            }
            // V2.2 では誤りだが、WCSC の棋譜中継は末尾に `$END_TIME` を書く。
            if parsed.is_header() && self.moves.is_some() {
                skipped = true;
                continue;
            }
            match parsed {
                Statement::Version => {}
                Statement::ExtendedComment(text) => match &mut self.moves {
                    Some(moves) => moves.append_comment(text),
                    None => push_line(&mut self.pre_move_comment, text),
                },
                Statement::Comment => {
                    skipped |= !(line_number == 1 && statement.starts_with("'CSA encoding="));
                }
                Statement::BlackName(name) => self
                    .metadata
                    .set_standard_metadata(RecordMetadataKey::BlackName, name),
                Statement::WhiteName(name) => self
                    .metadata
                    .set_standard_metadata(RecordMetadataKey::WhiteName, name),
                Statement::Metadata { key, value } => match csa_to_metadata_key(key) {
                    Some(standard) => self.metadata.set_standard_metadata(standard, value),
                    None => self.metadata.set_custom_metadata(key, value),
                },
                Statement::Handicap => self.read_handicap(statement),
                Statement::Rank => self
                    .read_rank(statement)
                    .map_err(InvalidCsaReason::PieceName)?,
                Statement::Pieces => {
                    let unread = self
                        .read_pieces(statement)
                        .map_err(InvalidCsaReason::PieceName)?;
                    skipped |= !is_blank(&unread);
                }
                Statement::FirstTurn(color) => {
                    self.color = color;
                    self.moves = Some(MoveSection::new(
                        self.start_position(),
                        &self.pre_move_comment,
                    ));
                }
                Statement::Move => {
                    if let Some(moves) = &mut self.moves {
                        let played = parse_csa_move(&moves.position, statement)?;
                        moves.append(played.into());
                    }
                    skipped |= !is_blank(statement.get(7..).unwrap_or_default());
                }
                Statement::SpecialMove(name) => {
                    if let Some(moves) = &mut self.moves {
                        let special = special_move_by_name(name, moves.position.color());
                        moves.append(special.into());
                    }
                }
                Statement::Elapsed(seconds) => {
                    if let Some(moves) = &mut self.moves {
                        if let Ok(seconds) = seconds.parse::<f64>() {
                            moves.set_elapsed_ms(seconds * 1e3);
                        }
                    }
                    skipped |= !is_blank(statement.get(1 + seconds.len()..).unwrap_or_default());
                }
            }
        }
        if skipped {
            self.skip(line_number, line);
        }
        Ok(())
    }

    fn skip(&mut self, line_number: usize, line: &str) {
        self.skipped_lines.push(SkippedLine {
            line_number,
            text: line.to_owned(),
        });
    }

    /// `PI` の行を読み、平手の局面から指定のマス目の駒を除く。
    fn read_handicap(&mut self, statement: &str) {
        self.reset_position(InitialPositionSfen::STANDARD);
        let (squares, _) = statement
            .as_bytes()
            .get(2..)
            .unwrap_or_default()
            .as_chunks::<4>();
        for [file, rank, ..] in squares {
            self.board.remove(Square::new(
                i32::from(file.saturating_sub(b'0')),
                i32::from(rank.saturating_sub(b'0')),
            ));
        }
    }

    /// `P1` から `P9` の行を読む。駒のないマス目は ` * ` のほかに ` *` も認める。
    fn read_rank(&mut self, statement: &str) -> Result<(), InvalidPieceNameError> {
        let rank = statement
            .as_bytes()
            .get(1)
            .map_or(0, |rank| i32::from(rank.saturating_sub(b'0')));
        let mut begin = 2;
        for x in 0..9 {
            let section = ascii_slice(statement, begin, begin + 3);
            begin += 3;
            if statement.as_bytes().get(begin) == Some(&b'*') {
                begin -= 1;
            }
            if section.starts_with(' ') {
                continue;
            }
            let color = if section.starts_with('+') {
                Color::Black
            } else {
                Color::White
            };
            let Some(kind) = csa_piece_type(ascii_slice(section, 1, section.len())) else {
                return Err(InvalidPieceNameError::new(section));
            };
            self.board
                .set(Square::new(9 - x, rank), Piece::new(color, kind));
        }
        Ok(())
    }

    /// `P+` と `P-` の行を読み、読まなかった文字列を返す。
    ///
    /// `00AL` があれば、残りの駒を全部持ち駒に加えて終える。文字は UTF-16 の単位で数える。
    fn read_pieces(&mut self, statement: &str) -> Result<String, InvalidPieceNameError> {
        let units: Vec<u16> = statement.encode_utf16().collect();
        let color = if units.get(1) == Some(&u16::from(b'+')) {
            Color::Black
        } else {
            Color::White
        };
        let (sections, rest) = units.get(2..).unwrap_or_default().as_chunks::<4>();
        for (index, section @ [file, rank, name @ ..]) in sections.iter().enumerate() {
            let text = String::from_utf16_lossy(section);
            if text == "00AL" {
                let counts = count_not_existing_pieces(&self.start_position());
                let hand = match color {
                    Color::Black => &mut self.black_hand,
                    Color::White => &mut self.white_hand,
                };
                for kind in HAND_PIECE_TYPES {
                    hand.add(kind, counts[kind]);
                }
                let after = units.get(2 + (index + 1) * 4..).unwrap_or_default();
                return Ok(String::from_utf16_lossy(after));
            }
            let Some(kind) = String::from_utf16(name)
                .ok()
                .and_then(|name| csa_piece_type(&name))
            else {
                return Err(InvalidPieceNameError::new(text));
            };
            let file = js_number_of_unit(*file);
            let rank = js_number_of_unit(*rank);
            if file != Some(0) && rank != Some(0) {
                if let (Some(file), Some(rank)) = (file, rank) {
                    self.board
                        .set(Square::new(file, rank), Piece::new(color, kind));
                }
                continue;
            }
            if HAND_PIECE_TYPES.contains(&kind) {
                let hand = match color {
                    Color::Black => &mut self.black_hand,
                    Color::White => &mut self.white_hand,
                };
                hand.add(kind, 1);
            }
        }
        Ok(String::from_utf16_lossy(rest))
    }

    fn finish(self) -> ImportedRecord {
        let mut record = match self.moves {
            Some(moves) => moves.record,
            None => MoveSection::new(self.start_position(), &self.pre_move_comment).record,
        };
        record.set_metadata(self.metadata);
        ImportedRecord {
            record,
            skipped_lines: self.skipped_lines,
        }
    }
}

/// 指し手を加えている途中の棋譜と、最後の手とその局面。
struct MoveSection {
    record: Record,
    current: NodeId,
    position: Position,
}

impl MoveSection {
    fn new(initial_position: Position, comment: &str) -> Self {
        let mut record = Record::new(initial_position.clone());
        let current = record.first().id();
        if let Some(mut first) = record.node_mut(current) {
            first.set_comment(comment);
        }
        Self {
            record,
            current,
            position: initial_position,
        }
    }

    /// 最後の手の次に手を加える。指せない手なら何もしない。
    fn append(&mut self, recorded_move: MoveOrSpecialMove) {
        let mut position = self.position.clone();
        if let MoveOrSpecialMove::Move(played) = recorded_move {
            if !position.do_move(played, FORCED) {
                return;
            }
        }
        let Some(appended) = self
            .record
            .append_after(self.current, recorded_move, FORCED)
        else {
            return;
        };
        self.current = appended;
        self.position = position;
    }

    fn append_comment(&mut self, line: &str) {
        if let Some(mut current) = self.record.node_mut(self.current) {
            current.push_comment_line(line);
        }
    }

    fn set_elapsed_ms(&mut self, elapsed_ms: f64) {
        if let Some(mut current) = self.record.node_mut(self.current) {
            current.set_elapsed_ms(elapsed_ms);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skipped(imported: &ImportedRecord) -> Vec<(usize, &str)> {
        imported
            .skipped_lines
            .iter()
            .map(|line| (line.line_number, line.text.as_str()))
            .collect()
    }

    fn moves_of(record: &Record) -> Vec<(usize, MoveOrSpecialMove)> {
        record
            .iter()
            .skip(1)
            .map(|node| (node.ply(), node.recorded_move().clone()))
            .collect()
    }

    #[test]
    fn unknown_lines_and_discarded_comments_are_returned_with_their_line_numbers() {
        let data = [
            "'CSA encoding=UTF-8",
            "V3.0",
            "'捨てるコメント",
            "知らない行",
            "",
            "   ",
            "'*開始局面のコメント",
            "'*",
            "'",
            "PI",
            "+",
            "+7776FU",
            "'*1手目のコメント",
        ]
        .join("\r\n");
        let imported = import_csa(&data).unwrap();
        assert_eq!(
            skipped(&imported),
            vec![
                (3, "'捨てるコメント"),
                (4, "知らない行"),
                (8, "'*"),
                (9, "'")
            ]
        );
        let first = imported.record.first();
        assert_eq!(first.comment(), "開始局面のコメント\n");
        assert_eq!(first.next().unwrap().comment(), "1手目のコメント\n");
    }

    #[test]
    fn the_encoding_line_is_returned_when_it_is_not_the_first_line() {
        let imported = import_csa("V3.0\n'CSA encoding=UTF-8\nPI\n+").unwrap();
        assert_eq!(skipped(&imported), vec![(2, "'CSA encoding=UTF-8")]);
    }

    #[test]
    fn a_line_with_an_unknown_statement_among_commas_is_returned_once_as_a_whole() {
        let imported = import_csa("PI,+\n+7776FU,xyz,T1,abc\n-3334FU,,T2,").unwrap();
        assert_eq!(skipped(&imported), vec![(2, "+7776FU,xyz,T1,abc")]);
        assert_eq!(imported.record.iter().count(), 3);
    }

    #[test]
    fn an_unreadable_statement_among_commas_gives_its_line_number_and_the_statement() {
        let error = import_csa("PI\n+\n+7776FU,-3334XX,+2726FU").unwrap_err();
        assert_eq!(error.line_number, 3);
        assert_eq!(
            error.reason,
            InvalidCsaReason::PieceName(InvalidPieceNameError::new("-3334XX"))
        );
        assert_eq!(error.to_string(), "Invalid piece name: -3334XX");
    }

    #[test]
    fn a_move_before_the_turn_line_is_an_invalid_line() {
        let error = import_csa("V2.2\nPI\n+7776FU\n+").unwrap_err();
        assert_eq!(error.line_number, 3);
        assert_eq!(
            error.reason,
            InvalidCsaReason::Line(InvalidLineError::new("+7776FU"))
        );
    }

    #[test]
    fn header_statements_in_the_move_section_are_returned_and_not_read() {
        let data = "N+A\nPI\n+\n+7776FU\n$END_TIME:2022/05/05 15:00:00\nN+B\n-\n-3334FU";
        let imported = import_csa(data).unwrap();
        assert_eq!(
            skipped(&imported),
            vec![(5, "$END_TIME:2022/05/05 15:00:00"), (6, "N+B"), (7, "-")]
        );
        let metadata = imported.record.metadata();
        assert_eq!(
            metadata.standard_metadata(RecordMetadataKey::BlackName),
            Some("A")
        );
        assert_eq!(
            metadata.standard_metadata(RecordMetadataKey::EndDatetime),
            None
        );
        assert_eq!(imported.record.iter().count(), 3);
    }

    #[test]
    fn lines_after_the_separator_of_a_later_game_are_returned_and_not_read() {
        let data = "PI\r\n+\r\n+7776FU\r\n/\r\nN+2局目\r\n\r\nPI\r\n+\r\n+2726FU\r\n";
        let imported = import_csa(data).unwrap();
        assert_eq!(
            skipped(&imported),
            vec![(5, "N+2局目"), (7, "PI"), (8, "+"), (9, "+2726FU")]
        );
        assert_eq!(moves_of(&imported.record).len(), 1);
        assert_eq!(
            imported.record.metadata().standard_metadata_keys().count(),
            0
        );

        let at_the_end = import_csa("PI\n+\n+7776FU\n/").unwrap();
        assert_eq!(skipped(&at_the_end), vec![]);
    }

    #[test]
    fn a_slash_line_that_is_not_a_separator_is_returned_as_unknown() {
        let imported = import_csa("/\nPI\n+\n+7776FU\n/ \n-3334FU").unwrap();
        assert_eq!(skipped(&imported), vec![(1, "/"), (5, "/ ")]);
        assert_eq!(moves_of(&imported.record).len(), 2);
    }

    #[test]
    fn moves_after_the_end_of_game_are_read_as_its_branch() {
        let record = import_csa("PI\n+\n+7776FU\n%TORYO\n-3334FU\n+2726FU")
            .unwrap()
            .record;
        let resigned = record.first().next().unwrap().next().unwrap();
        assert_eq!(
            resigned.recorded_move(),
            &MoveOrSpecialMove::Special(special_move(SpecialMoveType::Resign).into())
        );
        assert!(resigned.next().is_none());
        let branch = resigned.branch().unwrap();
        assert_eq!((branch.ply(), branch.branch_index()), (2, 1));
        assert_eq!(branch.next().unwrap().ply(), 3);
    }

    #[test]
    fn decimal_seconds_are_multiplied_by_1000_as_f64() {
        let record = import_csa("PI\n+\n+7776FU\nT1.005\n-3334FU\nT12.")
            .unwrap()
            .record;
        let first = record.first().next().unwrap();
        assert_eq!(first.elapsed_ms(), 1_004.999_999_999_999_9);
        assert_eq!(first.next().unwrap().elapsed_ms(), 12000.0);
    }

    #[test]
    fn a_line_with_characters_left_unread_after_a_statement_is_returned() {
        let data = "P+00FUab\nP-00AL00FU\nP+00KI  \nPI82XX\n+\n+7776FUxyz\nT1abc\n-3334FU  ,T2 \n%TORYO extra";
        let imported = import_csa(data).unwrap();
        assert_eq!(
            skipped(&imported),
            vec![
                (1, "P+00FUab"),
                (2, "P-00AL00FU"),
                (6, "+7776FUxyz"),
                (7, "T1abc")
            ]
        );
        assert_eq!(moves_of(&imported.record).len(), 3);
    }

    /// 段が 0 のマス目を指す指し手も読む。その駒は盤から消え、次に動かす手はエラーになる。
    #[test]
    fn a_piece_moved_to_a_square_numbered_outside_the_board_is_not_kept() {
        let record = import_csa("PI\n+\n+7770FU\n-3370FU").unwrap().record;
        let second = record.first().next().unwrap().next().unwrap();
        match second.recorded_move() {
            MoveOrSpecialMove::Move(played) => assert_eq!(played.captured_piece_type(), None),
            other => panic!("{other:?}"),
        }
        let error = import_csa("PI\n+\n+7770FU\n-3334FU\n+7076FU").unwrap_err();
        assert_eq!(error.line_number, 5);
        assert_eq!(
            error.reason,
            InvalidCsaReason::Move(InvalidMoveError::new("+7076FU"))
        );
    }

    /// UTF-16 の4単位ごとに区切るため、サロゲートペアの途中で切れることがある。
    #[test]
    fn a_surrogate_pair_cut_by_a_section_of_pieces_is_replaced_in_the_error() {
        let error = import_csa("P+00F𠮷\n+").unwrap_err();
        assert_eq!(error.line_number, 1);
        assert_eq!(
            error.reason,
            InvalidCsaReason::PieceName(InvalidPieceNameError::new("00F\u{FFFD}"))
        );
    }

    #[test]
    fn event_is_read_as_the_tournament() {
        let record = import_csa("$EVENT:第1期テスト戦\nPI\n+").unwrap().record;
        let metadata = record.metadata();
        assert_eq!(
            metadata.standard_metadata(RecordMetadataKey::Tournament),
            Some("第1期テスト戦")
        );
        assert_eq!(metadata.standard_metadata(RecordMetadataKey::Title), None);
    }

    #[test]
    fn names_of_object_prototype_are_read_as_unknown_metadata_keys() {
        for name in ["toString", "__proto__", "constructor", "hasOwnProperty"] {
            let record = import_csa(&format!("${name}:x\nPI\n+")).unwrap().record;
            assert_eq!(record.metadata().custom_metadata(name), Some("x"), "{name}");
            assert_eq!(record.metadata().standard_metadata_keys().count(), 0);
        }
    }

    /// `import_csa` は座標が数字の行だけを指し手とみなすため、`parse_csa_move` だけで起きる。
    #[test]
    fn a_destination_that_is_neither_a_digit_nor_a_space_is_an_invalid_move() {
        let position = Position::from_sfen(InitialPositionSfen::STANDARD).unwrap();
        for line in ["+77x6FU", "+776xFU", "+77６6FU"] {
            assert_eq!(
                parse_csa_move(&position, line),
                Err(InvalidCsaMoveError::Move(InvalidMoveError::new(line))),
                "{line}"
            );
        }
        assert_eq!(
            parse_csa_move(&position, "+77x6KY"),
            Err(InvalidCsaMoveError::PieceNotExists(
                PieceNotExistsError::new("+77x6KY")
            ))
        );
    }
}
