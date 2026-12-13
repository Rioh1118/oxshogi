//! CSA 形式。読み手（[`import_csa`]）と書き手（[`export_csa`]）と、1手を読む [`parse_csa_move`] と書く
//! [`format_csa_move`] と、特殊な指し手と CSA の語（`TORYO` など）の対応。
//!
//! 読み手は tsshogi 2.3.4 の `importCSA` と同じ木を作り、書き手は `exportCSA` と同じ文字列を書く。違える所は
//! `docs/tsshogi-differences.md` の DIFF-011・DIFF-019・DIFF-021。tsshogi に無いものとして、読み飛ばした行を返す。

mod export;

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
use crate::helpers::string::{append_line, is_js_space, split_lines};
use crate::moves::{
    any_special_move, special_move, Move, MoveFrom, MoveOrSpecialMove, SpecialMove, SpecialMoveType,
};
use crate::piece::{Piece, PieceType, HAND_PIECE_TYPES};
use crate::position::{count_not_existing_pieces, DoMoveOption, InitialPositionSfen, Position};
use crate::record::{ImportedRecord, NodeId, Record, RecordMetadata, RecordMetadataKey};
use crate::square::Square;

/// CSA の特殊な指し手の語 `name`（`%` を除いたもの）を、特殊な指し手にする。
///
/// `+ILLEGAL_ACTION`・`-ILLEGAL_ACTION` は、`color`（その手番）の側の反則負けか反則勝ちにする。CSA に無い語は、
/// その語を名前にした名前だけの特殊な指し手にする。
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

/// 特殊な指し手 `special` の CSA の語（`%` を除いたもの）。`color` はその手番。
///
/// CSA に語の無いもの（開始・不戦勝・不戦敗・トライと、名前だけの特殊な指し手）は `None`。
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

/// CSA の1手を読めなかった理由。tsshogi の `parseCSAMove` が返すエラーの4種。
///
/// どの型の `data` も、読めなかった文の全部（tsshogi と同じ）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidCsaMoveError {
    /// 先後の記号（`+`・`-`）が、局面の手番と合わない。`+` でなければ後手と読む。
    Turn(InvalidTurnError),
    /// 6・7 字目が CSA の駒の名前（`FU` など）でない。
    PieceName(InvalidPieceNameError),
    /// 移動元の升に駒が無い。筋か段が数字でも空白でもなく、升にならないときも含む。
    Move(InvalidMoveError),
    /// 移動元の駒が、書かれた駒の名前でも、それが成った駒でもない。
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

/// CSA を読めなかった行の行番号と、理由。
///
/// 理由の型と、その `data`（読めなかった文。`,` で区切った行では、その中の1つの文）は、tsshogi が返すエラーと同じ。
/// `Display` は tsshogi のエラーの文言と同じで、行番号を書かない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidCsaError {
    /// 1 から数えた、読めなかった行の行番号。
    pub line_number: usize,
    /// 読めなかった理由。
    pub reason: InvalidCsaReason,
}

/// CSA を読めなかった理由。tsshogi の `importCSA` が返すエラーの5種。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidCsaReason {
    /// 手番の行（`+`・`-`）より前にある、指し手・特殊な指し手・消費時間の文。
    Line(InvalidLineError),
    /// 盤面の段（`P1`〜`P9`）か駒別の開始局面（`P+`・`P-`）の、駒の名前を読めない。指し手の駒の名前を読めない。
    PieceName(InvalidPieceNameError),
    /// 指し手の先後の記号が、局面の手番と合わない。
    Turn(InvalidTurnError),
    /// 指し手の移動元の升に駒が無い。
    Move(InvalidMoveError),
    /// 指し手の移動元の駒が、書かれた駒の名前でも、それが成った駒でもない。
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

/// CSA の指し手の文 `line`（`+7776FU` など）を、局面 `position` の指し手にする。
///
/// tsshogi の `parseCSAMove` と同じく、文の形は見ずに字の位置で読む。1字目が `+` なら先手、ほかは後手で、
/// 手番と合わなければ [`InvalidCsaMoveError::Turn`]。2〜5 字目が移動元と移動先の筋・段で、空白の字は 0 と読む。
/// 移動元が `00` なら打つ手。6・7 字目の駒の名前が移動元の駒の成った種類なら、成る手にする。合法かは見ない。
///
/// 移動先の筋か段が数字でも空白でもない文は、[`InvalidCsaMoveError::Move`] を返す（DIFF-020）。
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
        // tsshogi は筋か段が NaN の升を作り、その升に駒が無いので指し手を作れない。
        _ => return Err(invalid_move()),
    };
    let to = match (coordinate(3), coordinate(4)) {
        (Some(file), Some(rank)) => Some(Square::new(file, rank)),
        _ => None,
    };
    // 移動先が升にならなくても、tsshogi と同じ順でエラーを決めるため、仮の升で指し手を作って見る。
    let mut played = position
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
    // DIFF-020: tsshogi は筋か段が NaN の移動先の指し手を返す。Rust の升は NaN を持てない。
    if to.is_none() {
        return Err(invalid_move());
    }
    Ok(played)
}

/// CSA の文字列 `data` を読み、棋譜の木と、読み飛ばした行を返す。
///
/// 読むのは tsshogi の `importCSA` と同じ文で、同じ木を作る。1行に `,` で区切った文は1つずつ読む（`'`・`N`・`$` で
/// 始まる行は区切らない）。`/` だけの行より後ろ（2局目から）は読まない。指し手は確認せずに指す。終局の後ろの指し手は、
/// その終局の手の分岐になる。tsshogi が読めない入力（手番の行より前の指し手、読めない駒の名前、指せない手など）は、
/// その行の行番号と理由を返す。
///
/// 次の行は、読み飛ばした行として [`ImportedRecord::skipped_lines`] に返す。行の中のどれか1つの文がこれに当たれば、
/// その行を1度だけ返す。
///
/// - どの種類の文とも読めない文のある行。空白だけの文は数えない
/// - 文の後ろに、tsshogi が読まずに捨てる字のある行（`+7776FUxyz`、`T1abc`、`P+` の `00AL` の後ろと 4 字に満たない残り）。
///   空白だけなら数えない
/// - `'` のコメントの行。手のコメントになるのは、中身のある `'*` の行だけ。1行目の `'CSA encoding=` は数えない
/// - 指し手の節（手番の行より後ろ）にある、見出しと開始局面の文（`$END_TIME` など）。tsshogi は読まずに飛ばす
/// - `/` だけの行より後ろの、空白だけでない行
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

/// 記録された手は確認せずに指す（tsshogi の `importCSA` と同じ）。
const FORCED: DoMoveOption = DoMoveOption {
    ignore_validation: true,
};

/// tsshogi の `data.replace(/\r?\n\/(\r?\n[\s\S]*)?$/, "")` と同じく、`/` だけの行の前で切る。`/` の後ろが改行か
/// 入力の終わりの、最初の `/` の行で切る。後ろの部分は、その最初の行番号と一緒に返す。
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
        // `/` の行の行番号は、その前にある改行の数に 1 を足したもの。後ろの部分はその次の行から。
        let separator_line_number = data[..=newline].matches('\n').count() + 1;
        return (&data[..cut], Some((separator_line_number + 1, later)));
    }
    (data, None)
}

/// 空か、JS の空白の字だけの文。
fn is_blank(statement: &str) -> bool {
    statement.chars().all(is_js_space)
}

/// JS の `Number(字)`。数字はその数、空白の字は 0、ほかは NaN（`None`）。
fn js_number_of_unit(unit: u16) -> Option<i32> {
    let c = char::from_u32(u32::from(unit))?;
    if let Some(digit) = c.to_digit(10).filter(|_| c.is_ascii_digit()) {
        return i32::try_from(digit).ok();
    }
    is_js_space(c).then_some(0)
}

/// CSA の駒の名前。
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

/// `$` の見出しのキーを、見出しの標準のキーにする。標準のキーに無いキーは `None`。
fn csa_to_metadata_key(key: &str) -> Option<RecordMetadataKey> {
    let standard = match key {
        // DIFF-011: tsshogi は表題（`TITLE`）に入れる。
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

/// 文の種類と、文から読む部分。tsshogi の `linePatterns` の `LineType` と同じ並び。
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
    /// 見出しと開始局面の文。指し手の節に現れると、tsshogi は読まずに飛ばす。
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

    /// 指し手の節の文。手番の行より前に現れると、tsshogi は読めない行とする。
    fn is_in_move_section(&self) -> bool {
        matches!(self, Self::Move | Self::SpecialMove(_) | Self::Elapsed(_))
    }
}

/// tsshogi の `parseLine` と同じく、`'`・`N`・`$` で始まる行はそのまま、ほかは `,` で区切って文にする。
fn split_statements(line: &str) -> Vec<&str> {
    if line.starts_with(['\'', 'N', '$']) {
        vec![line]
    } else {
        line.split(',').collect()
    }
}

/// 文の種類を、tsshogi の `linePatterns` の順に前から当てて決める。どれにも当たらなければ `None`。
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
    // `^\$([^:]+):(.+)$`: キーはコロンでない1字以上（改行の字も含む）、値は改行の字の無い1字以上。
    if let Some((key, value)) = statement
        .strip_prefix('$')
        .and_then(|rest| rest.split_once(':'))
    {
        if !key.is_empty() && is_js_dot_plus(value) {
            return Some(Statement::Metadata { key, value });
        }
    }
    // `^PI([1-9]{2}[A-Z]{2})*$`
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
    // `^P[1-9]( \* ?|[-+][A-Z][A-Z]){9}$`
    if let [b'P', rank, cells @ ..] = bytes {
        if is_nonzero_digit(*rank) && matches_rank_cells(cells, 9) {
            return Some(Statement::Rank);
        }
    }
    // `^P[-+]([0-9]{2}[A-Z]{2})*`: 後ろに何があっても当たる。
    if statement.starts_with("P+") || statement.starts_with("P-") {
        return Some(Statement::Pieces);
    }
    match statement {
        "+" => return Some(Statement::FirstTurn(Color::Black)),
        "-" => return Some(Statement::FirstTurn(Color::White)),
        _ => {}
    }
    // `^[-+][0-9]{4}[A-Z]{2}`
    if let [b'+' | b'-', a, b, c, d, e, f, ..] = bytes {
        if [a, b, c, d].iter().all(|digit| digit.is_ascii_digit())
            && e.is_ascii_uppercase()
            && f.is_ascii_uppercase()
        {
            return Some(Statement::Move);
        }
    }
    // `^%[-+A-Z_]+`: 名前は `%` の後ろの全部。
    if let [b'%', first, ..] = bytes {
        if matches!(first, b'-' | b'+' | b'_') || first.is_ascii_uppercase() {
            return Some(Statement::SpecialMove(
                statement.get(1..).unwrap_or_default(),
            ));
        }
    }
    // `^T([0-9]+(?:\.[0-9]*)?)`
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

/// JS の `(.+)$`: 1字以上で、改行の字（`\n`・`\r`・U+2028・U+2029）が無い。
fn is_js_dot_plus(text: &str) -> bool {
    !text.is_empty() && !text.contains(['\n', '\r', '\u{2028}', '\u{2029}'])
}

fn is_nonzero_digit(byte: u8) -> bool {
    (b'1'..=b'9').contains(&byte)
}

/// `( \* ?|[-+][A-Z][A-Z]){count}$`。空きの升は ` * ` を先に試し、だめなら ` *` で試す。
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

/// JS の `slice(begin, end)` と同じく、範囲を長さに丸めて切る。`text` は ASCII だけの文。
fn ascii_slice(text: &str, begin: usize, end: usize) -> &str {
    let end = end.min(text.len());
    text.get(begin.min(end)..end).unwrap_or_default()
}

/// 1行ずつ読み、木を組む。tsshogi の `importCSA` の中の変数を欄に持つ。
struct Reader {
    metadata: RecordMetadata,
    // 開始局面。手番の行に来るまで、開始局面の文が書き換える。
    board: Board,
    color: Color,
    black_hand: Hand,
    white_hand: Hand,
    pre_move_comment: String,
    // 手番の行に来たら作る。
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
            // tsshogi の注記: WCSC の棋譜中継はファイルの末尾に `$END_TIME` を書き、V2.2 では誤りだが読めないと困るので
            // 飛ばす。中身は木に残らないので、読み飛ばした行として返す。
            if parsed.is_header() && self.moves.is_some() {
                skipped = true;
                continue;
            }
            match parsed {
                Statement::Version => {}
                Statement::ExtendedComment(text) => match &mut self.moves {
                    Some(moves) => moves.append_comment(text),
                    None => self.pre_move_comment = append_line(&self.pre_move_comment, text),
                },
                // V3.0 の1行目の文字コードの宣言は、文字コードを決めるときに読む行なので数えない。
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
                    // tsshogi は 7 字の後ろを読まない（`+7776FUxyz`）。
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
                        // tsshogi と同じく、秒を f64 で読んで 1000 を掛ける（`T1.005` は 1004.9999999999999 ミリ秒）。
                        if let Ok(seconds) = seconds.parse::<f64>() {
                            moves.set_elapsed_ms(seconds * 1e3);
                        }
                    }
                    // tsshogi は秒の数の後ろを読まない（`T1abc`）。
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

    /// `PI` の行。平手に戻し、続く `82HI` などの升の駒を除く。駒の名前は見ない。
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

    /// 盤面の段（`P1-KY-KE…`）。駒のある升だけを置き、空きの升は前の駒を残す。tsshogi と同じく、空白が詰まった
    /// 空きの升（` * * `）は、次の字が `*` なら1字戻って読む。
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

    /// 駒別の開始局面（`P+00KI` など）。升が `00` なら持ち駒に足す。`00AL` は残りの駒を全部、持ち駒に足して止める。
    /// tsshogi と同じく UTF-16 の単位で 4 字ずつ読む。読まなかった後ろ（`00AL` の後ろと、4 字に満たない残り）を返す。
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
                // tsshogi は筋か段が NaN の升に置くと、盤の外の欄に駒を持ち、局面には現れない。
                if let (Some(file), Some(rank)) = (file, rank) {
                    self.board
                        .set(Square::new(file, rank), Piece::new(color, kind));
                }
                continue;
            }
            // DIFF-001: 玉と成った駒の枚数は、tsshogi では NaN になり、局面に現れない。Rust は足さない。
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

/// 指し手の節の木と今の手。CSA は分岐を書かないので、今の手はいつも最後に足した手。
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

    /// 今の手の次に手を足し、足した手を今の手にする。tsshogi の `Record.append` と同じく、今の手が特殊な指し手なら
    /// その前の手の次に足し、指せなければ何も変えない。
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
        let Some(comment) = self
            .record
            .node(self.current)
            .map(|current| append_line(current.comment(), line))
        else {
            return;
        };
        if let Some(mut current) = self.record.node_mut(self.current) {
            current.set_comment(comment);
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

    // DIFF-007: tsshogi は番号が 0〜80 の外の升（段 0、`09` など）へ動かした駒を盤に持ち続け、後の手で取ったり動かしたり
    // できる。Rust の盤はその駒を持たないので、取る手は何も取らず、その升から動かす手は指せない手になる。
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

    // DIFF-024: 駒別の開始局面を UTF-16 の 4 単位ずつ切ると、サロゲートペアの字が分かれる。tsshogi はエラーの data に
    // 片割れのサロゲートを返す。Rust の文字列は片割れを持てないので U+FFFD にする。
    #[test]
    fn a_surrogate_pair_cut_by_a_section_of_pieces_is_replaced_in_the_error() {
        let error = import_csa("P+00F𠮷\n+").unwrap_err();
        assert_eq!(error.line_number, 1);
        assert_eq!(
            error.reason,
            InvalidCsaReason::PieceName(InvalidPieceNameError::new("00F\u{FFFD}"))
        );
    }

    // DIFF-011: tsshogi は `$EVENT` を見出しの表題（`TITLE`）に入れる。Rust は棋戦（`TOURNAMENT`）に入れる。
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

    // DIFF-019: tsshogi は `$` のキーを普通のオブジェクトで引き、`toString` などに `Object.prototype` の関数か
    // オブジェクトを返して、それをキーにした標準の見出しに入れる。Rust は、その語をキーにした知らない見出しに入れる。
    #[test]
    fn names_of_object_prototype_are_read_as_unknown_metadata_keys() {
        for name in ["toString", "__proto__", "constructor", "hasOwnProperty"] {
            let record = import_csa(&format!("${name}:x\nPI\n+")).unwrap().record;
            assert_eq!(record.metadata().custom_metadata(name), Some("x"), "{name}");
            assert_eq!(record.metadata().standard_metadata_keys().count(), 0);
        }
    }

    // DIFF-020: tsshogi は移動先の筋か段が NaN の升（`Number("x")`）の指し手を返す。Rust の升は NaN を持てないので、
    // 指せない手とする。`import_csa` は数字の文だけを指し手と読むので、`parse_csa_move` でだけ起きる。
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
        // 移動元の駒の名前の違いは、移動先より先に見る（tsshogi と同じ順）。
        assert_eq!(
            parse_csa_move(&position, "+77x6KY"),
            Err(InvalidCsaMoveError::PieceNotExists(
                PieceNotExistsError::new("+77x6KY")
            ))
        );
    }
}
