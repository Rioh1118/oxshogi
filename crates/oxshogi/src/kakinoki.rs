//! 柿木形式（KIF・KI2）と局面図（BOD）。KIF と KI2 の読み手（[`import_kif`]・[`import_ki2`]）と書き手（[`export_kif`]・
//! [`export_ki2`]・[`export_bod`]）と、見出しの語と標準のキーの対応と、KIF の指し手の書き方。
//!
//! 読み手は tsshogi 2.3.4 の `importKIF`・`importKI2` と同じ木を作り、書き手は `exportKIF` などと同じ文字列を書く。
//! 違える所は `docs/tsshogi-differences.md` の DIFF-012・DIFF-019。tsshogi に無いものとして、読み飛ばした行を返す。

mod export;

pub use export::{export_bod, export_ki2, export_kif, Ki2ExportOptions, KifExportOptions};

use std::collections::HashMap;
use std::error::Error;
use std::fmt;

use crate::board::Board;
use crate::color::Color;
use crate::errors::{
    InvalidBoardError, InvalidDestinationError, InvalidHandPieceError, InvalidLineError,
    InvalidMoveError, InvalidMoveNumberError, SkippedLine,
};
use crate::hand::Hand;
use crate::helpers::string::{append_line, is_js_space, split_lines, trim_js};
use crate::moves::{
    any_special_move, special_move, Move, MoveFrom, MoveOrSpecialMove, SpecialMove, SpecialMoveType,
};
use crate::piece::{Piece, HAND_PIECE_TYPES};
use crate::position::{DoMoveOption, InitialPositionSfen, Position};
use crate::record::{ImportedRecord, NodeId, Record, RecordMetadata, RecordMetadataKey};
use crate::square::Square;
use crate::text::{
    parse_moves, piece_type_to_string_for_move, push_square, string_to_number, string_to_piece_type,
};

/// KIF の見出しの語（`先手`、`棋戦` など）を、見出しの標準のキーにする。標準のキーに無い語は `None`。
pub fn kakinoki_to_metadata_key(key: &str) -> Option<RecordMetadataKey> {
    use RecordMetadataKey as Key;
    let standard = match key {
        "先手" => Key::BlackName,
        "後手" => Key::WhiteName,
        "下手" => Key::ShitateName,
        "上手" => Key::UwateName,
        "開始日時" => Key::StartDatetime,
        "終了日時" => Key::EndDatetime,
        "対局日" => Key::Date,
        "棋戦" => Key::Tournament,
        "戦型" => Key::Strategy,
        "表題" => Key::Title,
        "持ち時間" => Key::TimeLimit,
        "秒読み" => Key::Byoyomi,
        "消費時間" => Key::TimeSpent,
        "場所" => Key::Place,
        "掲載" => Key::PostedOn,
        "備考" => Key::Note,
        "先手省略名" => Key::BlackShortName,
        "後手省略名" => Key::WhiteShortName,
        "記録係" => Key::Scorekeeper,
        "作品番号" => Key::OpusNo,
        "作品名" => Key::OpusName,
        "作者" => Key::Author,
        "発表誌" => Key::PublishedBy,
        "発表年月" => Key::PublishedAt,
        "出典" => Key::Source,
        "手数" => Key::Length,
        "完全性" => Key::Integrity,
        "分類" => Key::Category,
        "受賞" => Key::Award,
        "先手持ち時間" => Key::BlackTimeLimit,
        "後手持ち時間" => Key::WhiteTimeLimit,
        "最大手数" => Key::MaxMoves,
        "持将棋" => Key::Jishogi,
        _ => return None,
    };
    Some(standard)
}

/// 見出しの標準のキーを、KIF の見出しの語にする。[`kakinoki_to_metadata_key`] の逆。
pub fn metadata_key_to_kakinoki(key: RecordMetadataKey) -> &'static str {
    use RecordMetadataKey as Key;
    match key {
        Key::BlackName => "先手",
        Key::WhiteName => "後手",
        Key::ShitateName => "下手",
        Key::UwateName => "上手",
        Key::StartDatetime => "開始日時",
        Key::EndDatetime => "終了日時",
        Key::Date => "対局日",
        Key::Tournament => "棋戦",
        Key::Strategy => "戦型",
        Key::Title => "表題",
        Key::TimeLimit => "持ち時間",
        Key::Byoyomi => "秒読み",
        Key::TimeSpent => "消費時間",
        Key::Place => "場所",
        Key::PostedOn => "掲載",
        Key::Note => "備考",
        Key::BlackShortName => "先手省略名",
        Key::WhiteShortName => "後手省略名",
        Key::Scorekeeper => "記録係",
        Key::OpusNo => "作品番号",
        Key::OpusName => "作品名",
        Key::Author => "作者",
        Key::PublishedBy => "発表誌",
        Key::PublishedAt => "発表年月",
        Key::Source => "出典",
        Key::Length => "手数",
        Key::Integrity => "完全性",
        Key::Category => "分類",
        Key::Award => "受賞",
        Key::BlackTimeLimit => "先手持ち時間",
        Key::WhiteTimeLimit => "後手持ち時間",
        Key::MaxMoves => "最大手数",
        Key::Jishogi => "持将棋",
    }
}

/// [`format_kif_move`] の書き方の指定。既定は、直前の手が無く、空白を足さない。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FormatKifMoveOptions {
    /// 直前の指し手。移動先がこの手と同じ升なら、升を `同　` と書く。
    pub prev: Option<Move>,
    /// 真なら、KIF の指し手の欄の幅に揃えるよう、後ろに半角の空白を足す。
    pub padding: bool,
}

/// 指し手 `played` を KIF の指し手の欄の文字列（`７六歩(77)`・`同　角成(88)`・`５五角打`）にする。
///
/// 移動先の升（直前の手と同じ升なら `同　`）、駒の名前、成るなら `成`、動かす手は移動元の `(筋段)`、打つ手は `打` の順に
/// 繋ぐ。KI2 と違い、相対表記と `不成` を書かず、打は必ず書く（R-KIF-006）。`padding` が真なら、7字の動かす手に2つ、
/// 打つ手に4つ、半角の空白を足す。盤の外の筋と段は、tsshogi と同じく `undefined` と書く。
pub fn format_kif_move(played: Move, options: FormatKifMoveOptions) -> String {
    let mut text = String::new();
    push_square(&mut text, played.to(), options.prev);
    text.push_str(piece_type_to_string_for_move(played.piece_type()));
    if played.promote() {
        text.push('成');
    }
    match played.from() {
        MoveFrom::Square(from) => {
            text.push_str(&format!("({}{})", from.file(), from.rank()));
            // tsshogi は UTF-16 の単位で数える。字は全部 BMP にあるので、字数と同じ。
            if options.padding && text.chars().count() == 7 {
                text.push_str("  ");
            }
        }
        MoveFrom::Drop(_) => {
            text.push('打');
            if options.padding {
                text.push_str("    ");
            }
        }
    }
    text
}

/// 柿木形式の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KakinokiFormatType {
    /// KIF。指し手は1行に1手で、手数と移動元を書く。
    Kif,
    /// KI2。指し手は手番の記号で始まり、1行に何手も並べられる。
    Ki2,
}

/// KIF・KI2 を読めなかった行の行番号と、理由。
///
/// 理由の型と、その `data`（読めなかった行か、行の中の読めなかった部分）は、tsshogi が返すエラーと同じ。
/// `Display` は tsshogi のエラーの文言と同じで、行番号を書かない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidKakinokiError {
    /// 1 から数えた、読めなかった行の行番号。
    pub line_number: usize,
    /// 読めなかった理由。
    pub reason: InvalidKakinokiReason,
}

/// KIF・KI2 を読めなかった理由。tsshogi の `importKIF`・`importKI2` が返すエラーの6種。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidKakinokiReason {
    /// 形式に合わない行。指し手の後の局面の行、KI2 の中の KIF の指し手の行、KIF の中の KI2 の指し手の行。
    Line(InvalidLineError),
    /// 盤面の行が 21 字に足りないか、段を読めない。
    Board(InvalidBoardError),
    /// 持ち駒の行に、駒の名前で始まらない語がある。
    HandPiece(InvalidHandPieceError),
    /// 指し手を読めない。KIF では移動元に駒が無い手と、手数の後に読める語の無い行。KI2 では読めない手（[`parse_moves`]）。
    Move(InvalidMoveError),
    /// KIF の手数が 0 か、KI2 の `変化：` の手数を読めないか、手数が 0 か今の手より2手以上先。
    MoveNumber(InvalidMoveNumberError),
    /// KIF の `同` の前に指し手が無い。
    Destination(InvalidDestinationError),
}

impl fmt::Display for InvalidKakinokiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let error: &dyn fmt::Display = match &self.reason {
            InvalidKakinokiReason::Line(error) => error,
            InvalidKakinokiReason::Board(error) => error,
            InvalidKakinokiReason::HandPiece(error) => error,
            InvalidKakinokiReason::Move(error) => error,
            InvalidKakinokiReason::MoveNumber(error) => error,
            InvalidKakinokiReason::Destination(error) => error,
        };
        error.fmt(f)
    }
}

impl Error for InvalidKakinokiError {}

/// KIF の文字列 `data` を読み、棋譜の木と、読み飛ばした行を返す。
///
/// 読むのは tsshogi の `importKIF` と同じ行で、同じ木を作る。読めない行のうち、どの種類の行とも読めない行は飛ばして
/// 続け、[`ImportedRecord::skipped_lines`] に返す。空白だけの行、`#` の行、KIF と局面図の飾りの行（`手数----指手--`、
/// `手数＝`、筋の数字の行、`+---+` の枠）、意味の分かっている行（`まで`、`変化：`）は、読み飛ばした行に数えない。
/// 指し手の形で書かれているが読めない行（`   3 ７七xx(xx)`）は、tsshogi と同じく名前だけの特殊な指し手として木に
/// 入れ、読み飛ばした行にも返す。手合割の名前を読めない行は、盤面の行もほかの手合割の行も開始局面を決めなかった
/// ときだけ返す。
///
/// 指し手は確認せずに指す（反則手が記録された棋譜も読む）。`封じ手` などの名前だけの特殊な指し手の後ろの手は、
/// その特殊な指し手の分岐になる。tsshogi が読めない入力（壊れた指し手の行、指し手の後の局面の行など）は、
/// その行の行番号と理由を返す。
pub fn import_kif(data: &str) -> Result<ImportedRecord, InvalidKakinokiError> {
    import_kakinoki(data, KakinokiFormatType::Kif)
}

/// KI2 の文字列 `data` を読み、棋譜の木と、読み飛ばした行を返す。
///
/// 読むのは tsshogi の `importKI2` と同じ行で、同じ木を作る。読み飛ばした行と読めない入力は [`import_kif`] と同じ。
/// 終局は `まで` の行から読み、`変化：` の行で分岐へ移る。
pub fn import_ki2(data: &str) -> Result<ImportedRecord, InvalidKakinokiError> {
    import_kakinoki(data, KakinokiFormatType::Ki2)
}

/// 記録された手は確認せずに指す（tsshogi の `importKIF`・`importKI2` と同じ）。
const FORCED: DoMoveOption = DoMoveOption {
    ignore_validation: true,
};

fn import_kakinoki(
    data: &str,
    format: KakinokiFormatType,
) -> Result<ImportedRecord, InvalidKakinokiError> {
    let mut reader = Reader::new(format);
    for (index, line) in split_lines(data).enumerate() {
        reader
            .read_line(index + 1, line)
            .map_err(|reason| InvalidKakinokiError {
                line_number: index + 1,
                reason,
            })?;
    }
    Ok(reader.finish())
}

/// 行の種類と、行から読む部分。tsshogi の `parseLine` の `LineType` と同じ並び。
enum ParsedLine<'a> {
    ProgramComment,
    Metadata { key: &'a str, value: &'a str },
    Handicap(&'a str),
    BlackHand(&'a str),
    WhiteHand(&'a str),
    Board(&'a str),
    BlackTurn,
    WhiteTurn,
    Move(&'a str),
    Move2(&'a str),
    Branch(&'a str),
    Comment(&'a str),
    Bookmark(&'a str),
    EndOfGame(&'a str),
    Unknown,
}

impl ParsedLine<'_> {
    /// 開始局面を書く行。指し手の節に入った後に現れると、tsshogi は読めない行とする。
    fn is_position(&self) -> bool {
        matches!(
            self,
            Self::Handicap(_)
                | Self::BlackHand(_)
                | Self::WhiteHand(_)
                | Self::Board(_)
                | Self::BlackTurn
                | Self::WhiteTurn
        )
    }
}

/// 行の種類を、tsshogi の `linePatterns` の順に前から当てて決める。どれにも当たらなければ見出しの行か、知らない行。
fn parse_line(line: &str) -> ParsedLine<'_> {
    if line.starts_with('#') {
        return ParsedLine::ProgramComment;
    }
    if let Some(rest) = line.strip_prefix("手合割").and_then(strip_colon) {
        return ParsedLine::Handicap(rest);
    }
    if let Some(rest) = strip_any_prefix(line, &["先手の持駒", "下手の持駒"]).and_then(strip_colon)
    {
        return ParsedLine::BlackHand(rest);
    }
    if let Some(rest) = strip_any_prefix(line, &["後手の持駒", "上手の持駒"]).and_then(strip_colon)
    {
        return ParsedLine::WhiteHand(rest);
    }
    if line.starts_with('|') {
        return ParsedLine::Board(line);
    }
    if strip_any_prefix(line, &["先手番", "下手番"]).is_some() {
        return ParsedLine::BlackTurn;
    }
    if strip_any_prefix(line, &["後手番", "上手番"]).is_some() {
        return ParsedLine::WhiteTurn;
    }
    if starts_with_move_number(line) {
        return ParsedLine::Move(line);
    }
    if line
        .trim_start_matches([' ', '\u{3000}'])
        .starts_with(['▲', '△', '▼', '▽', '☗', '☖'])
    {
        return ParsedLine::Move2(line);
    }
    if let Some(rest) = line
        .trim_start_matches([' ', '\u{3000}'])
        .strip_prefix("変化")
        .and_then(strip_colon)
    {
        return ParsedLine::Branch(rest.trim_start_matches([' ', '\u{3000}']));
    }
    if let Some(rest) = line.strip_prefix('*') {
        return ParsedLine::Comment(rest);
    }
    if let Some(rest) = line.strip_prefix('&') {
        return ParsedLine::Bookmark(rest);
    }
    if let Some(rest) = line.strip_prefix("まで") {
        return ParsedLine::EndOfGame(strip_end_of_game_prefix(rest));
    }
    // `^[^ ：:]+[：:]`: 半角の空白とコロンの無い1字以上の語の後に、コロンが続く。
    let key_end = line.find([' ', '：', ':']).unwrap_or(line.len());
    if key_end > 0 {
        if let Some(value) = strip_colon(&line[key_end..]) {
            return ParsedLine::Metadata {
                key: &line[..key_end],
                value,
            };
        }
    }
    ParsedLine::Unknown
}

/// 先頭の全角か半角のコロン1字を除く。
fn strip_colon(s: &str) -> Option<&str> {
    s.strip_prefix(['：', ':'])
}

fn strip_any_prefix<'a>(s: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    prefixes.iter().find_map(|prefix| s.strip_prefix(prefix))
}

/// `^ *[0-9]+ +`: 半角の空白、手数、1つ以上の半角の空白。
fn starts_with_move_number(line: &str) -> bool {
    let rest = line.trim_start_matches(' ');
    let after_digits = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    after_digits.len() < rest.len() && after_digits.starts_with(' ')
}

/// `まで` の後の `、?([0-9]+手で)?` を除く。
fn strip_end_of_game_prefix(rest: &str) -> &str {
    let rest = rest.strip_prefix('、').unwrap_or(rest);
    let after_digits = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    match after_digits.strip_prefix("手で") {
        Some(after) if after_digits.len() < rest.len() => after,
        _ => rest,
    }
}

/// 読み飛ばした行に数えない、知らない行。KIF の指し手の見出し、局面図の手数の行、筋の数字の行、盤の枠、空白だけの行。
/// tsshogi の書き手（`exportKIF`・`exportBOD`）が書く行と、利用者の obs-shogi が指し手の無い棋譜で許す行に揃えた。
fn is_decoration(line: &str) -> bool {
    let line = line.trim_end_matches(is_js_space);
    if line.is_empty() || line.starts_with("手数＝") {
        return true;
    }
    if let Some(rest) = line.strip_prefix("手数") {
        // `^手数-+指手-+`
        let after_dashes = rest.trim_start_matches('-');
        if after_dashes.len() < rest.len() {
            if let Some(after) = after_dashes.strip_prefix("指手") {
                return after.starts_with('-');
            }
        }
        return false;
    }
    if line
        .chars()
        .all(|c| is_js_space(c) || ('１'..='９').contains(&c))
    {
        return true;
    }
    // `^\+-+\+$`
    line.strip_prefix('+')
        .and_then(|rest| rest.strip_suffix('+'))
        .is_some_and(|dashes| !dashes.is_empty() && dashes.chars().all(|c| c == '-'))
}

/// 1行ずつ読み、木を組む。tsshogi の `importKakinoki` の中の変数を欄に持つ。
struct Reader {
    format: KakinokiFormatType,
    metadata: RecordMetadata,
    // 開始局面。指し手の節に入るまで、局面の行が書き換える。
    board: Board,
    color: Color,
    black_hand: Hand,
    white_hand: Hand,
    pre_move_comment: String,
    pre_move_bookmark: String,
    // 手合割の名前か盤面の行で、開始局面を読んだか。
    start_position_read: bool,
    // 読めなかった手合割の名前の行。開始局面をほかの行で読まなければ、読み飛ばした行になる。
    unknown_handicaps: Vec<SkippedLine>,
    // 指し手の節に入ったら作る。
    tree: Option<Tree>,
    skipped_lines: Vec<SkippedLine>,
}

impl Reader {
    fn new(format: KakinokiFormatType) -> Self {
        let mut reader = Self {
            format,
            metadata: RecordMetadata::new(),
            board: Board::new(),
            color: Color::Black,
            black_hand: Hand::new(),
            white_hand: Hand::new(),
            pre_move_comment: String::new(),
            pre_move_bookmark: String::new(),
            start_position_read: false,
            unknown_handicaps: Vec::new(),
            tree: None,
            skipped_lines: Vec::new(),
        };
        reader.reset_position(InitialPositionSfen::STANDARD);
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

    fn read_line(&mut self, line_number: usize, line: &str) -> Result<(), InvalidKakinokiReason> {
        if line.is_empty() {
            return Ok(());
        }
        let parsed = parse_line(line);
        if self.tree.is_some() && parsed.is_position() {
            return Err(InvalidKakinokiReason::Line(InvalidLineError::new(line)));
        }
        match parsed {
            ParsedLine::Metadata { key, value } => match kakinoki_to_metadata_key(key) {
                Some(standard) => self.metadata.set_standard_metadata(standard, value),
                None => self.metadata.set_custom_metadata(key, value),
            },
            ParsedLine::Handicap(name) => match handicap_sfen(trim_js(name)) {
                Some(sfen) => {
                    self.reset_position(sfen);
                    self.start_position_read = true;
                }
                None => self.unknown_handicaps.push(SkippedLine {
                    line_number,
                    text: line.to_owned(),
                }),
            },
            ParsedLine::BlackHand(text) => {
                read_hand(&mut self.black_hand, text).map_err(InvalidKakinokiReason::HandPiece)?;
            }
            ParsedLine::WhiteHand(text) => {
                read_hand(&mut self.white_hand, text).map_err(InvalidKakinokiReason::HandPiece)?;
            }
            ParsedLine::Board(text) => {
                read_board(&mut self.board, text).map_err(InvalidKakinokiReason::Board)?;
                self.start_position_read = true;
            }
            ParsedLine::BlackTurn => self.color = Color::Black,
            ParsedLine::WhiteTurn => self.color = Color::White,
            ParsedLine::Move(text) => {
                if self.format != KakinokiFormatType::Kif {
                    return Err(InvalidKakinokiReason::Line(InvalidLineError::new(line)));
                }
                if self.tree().read_move(text)? == MoveLine::Unreadable {
                    self.skip(line_number, line);
                }
            }
            ParsedLine::Move2(text) => {
                if self.format != KakinokiFormatType::Ki2 {
                    return Err(InvalidKakinokiReason::Line(InvalidLineError::new(line)));
                }
                self.tree().read_move2(text)?;
            }
            ParsedLine::Branch(text) => {
                // KIF は手数で分岐が決まるので読まない。指し手の前の `変化：` は、ShogiHome の不具合で見出しに
                // 書かれることがあり、tsshogi と同じく読まない。
                if self.format == KakinokiFormatType::Ki2 {
                    if let Some(tree) = &mut self.tree {
                        tree.read_branch(text)?;
                    }
                }
            }
            ParsedLine::Comment(text) => match &mut self.tree {
                Some(tree) => tree.append_comment(text),
                None => self.pre_move_comment = append_line(&self.pre_move_comment, text),
            },
            ParsedLine::Bookmark(text) => match &mut self.tree {
                Some(tree) => tree.set_bookmark(text),
                None => text.clone_into(&mut self.pre_move_bookmark),
            },
            ParsedLine::EndOfGame(text) => {
                // KIF は終局も指し手の行に書くので読まない。
                if self.format == KakinokiFormatType::Ki2 {
                    self.tree().read_end_of_game(text);
                }
            }
            ParsedLine::ProgramComment => {}
            ParsedLine::Unknown => {
                if !is_decoration(line) {
                    self.skip(line_number, line);
                }
            }
        }
        Ok(())
    }

    fn skip(&mut self, line_number: usize, line: &str) {
        self.skipped_lines.push(SkippedLine {
            line_number,
            text: line.to_owned(),
        });
    }

    /// 指し手の節の木。まだ指し手の節に入っていなければ、ここまでの局面とコメントで作る。
    fn tree(&mut self) -> &mut Tree {
        if self.tree.is_none() {
            self.report_unknown_handicaps();
        }
        self.tree.get_or_insert_with(|| {
            let initial_position = Position::from_parts(
                self.board.clone(),
                self.color,
                self.black_hand.clone(),
                self.white_hand.clone(),
            );
            Tree::new(
                initial_position,
                &self.pre_move_comment,
                &self.pre_move_bookmark,
            )
        })
    }

    /// 開始局面を読まないまま指し手の節に入ったら、読めなかった手合割の名前の行を読み飛ばした行に足す。
    /// 開始局面は平手のままで、取り違えている。盤面の行で開始局面を読んだときは、`手合割：詰将棋`（マイナビ系の
    /// ソフトが書く）のように、名前を読めなくても局面は正しいので返さない。
    fn report_unknown_handicaps(&mut self) {
        if self.start_position_read || self.unknown_handicaps.is_empty() {
            return;
        }
        self.skipped_lines.append(&mut self.unknown_handicaps);
        self.skipped_lines
            .sort_by_key(|skipped| skipped.line_number);
    }

    fn finish(mut self) -> ImportedRecord {
        self.tree();
        let mut record = self.tree.map(|tree| tree.record).unwrap_or_default();
        record.set_metadata(self.metadata);
        ImportedRecord {
            record,
            skipped_lines: self.skipped_lines,
        }
    }
}

/// 手合割の名前の開始局面。tsshogi の知らない名前は `None` で、tsshogi と同じく局面を変えない（`詰将棋` など）。
fn handicap_sfen(name: &str) -> Option<&'static str> {
    let sfen = match name {
        "平手" => InitialPositionSfen::STANDARD,
        "香落ち" => InitialPositionSfen::HANDICAP_LANCE,
        "右香落ち" => InitialPositionSfen::HANDICAP_RIGHT_LANCE,
        "角落ち" => InitialPositionSfen::HANDICAP_BISHOP,
        "飛車落ち" => InitialPositionSfen::HANDICAP_ROOK,
        "飛香落ち" => InitialPositionSfen::HANDICAP_ROOK_LANCE,
        "二枚落ち" => InitialPositionSfen::HANDICAP_2PIECES,
        "四枚落ち" => InitialPositionSfen::HANDICAP_4PIECES,
        "六枚落ち" => InitialPositionSfen::HANDICAP_6PIECES,
        "八枚落ち" => InitialPositionSfen::HANDICAP_8PIECES,
        "十枚落ち" => InitialPositionSfen::HANDICAP_10PIECES,
        "その他" => InitialPositionSfen::EMPTY,
        // DIFF-012: tsshogi の知らない5種。配置は spec/40-handicap.md（R-HC-003）。上手が先に指す（R-HC-001）。
        "三枚落ち" => "lnsgkgsn1/9/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1",
        "五枚落ち" => "2sgkgsn1/9/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1",
        "左五枚落ち" => "1nsgkgs2/9/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1",
        "右七枚落ち" => "3gkgs2/9/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1",
        "左七枚落ち" => "2sgkg3/9/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1",
        _ => return None,
    };
    Some(sfen)
}

/// 持ち駒の行。語は半角か全角の空白で区切り、1字目が駒、残りが枚数（無ければ 1 枚）。`なし` と空の語は飛ばす。
fn read_hand(hand: &mut Hand, text: &str) -> Result<(), InvalidHandPieceError> {
    for section in text.split([' ', '\u{3000}']) {
        if section.is_empty() || section == "なし" {
            continue;
        }
        let mut chars = section.chars();
        let piece = chars.next().map(String::from).unwrap_or_default();
        let Some(kind) = string_to_piece_type(&piece) else {
            return Err(InvalidHandPieceError::new(section));
        };
        let n = string_to_number(chars.as_str()).unwrap_or(1);
        // DIFF-001: 玉と成った駒の枚数は、tsshogi では NaN になり、局面に現れない。Rust は足さない。
        if HAND_PIECE_TYPES.contains(&kind) {
            hand.add(kind, n);
        }
    }
    Ok(())
}

/// 盤面の行（`| ・v桂 ・ …|一`）。段は 21 字目、駒は 2 字ずつで `v` が後手。tsshogi と同じく UTF-16 の単位で数える。
fn read_board(board: &mut Board, text: &str) -> Result<(), InvalidBoardError> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let unit_text = |index: usize| {
        units
            .get(index)
            .and_then(|unit| char::from_u32(u32::from(*unit)))
            .map(String::from)
            .unwrap_or_default()
    };
    if units.len() < 21 {
        return Err(InvalidBoardError::new(text));
    }
    let Some(rank) = string_to_number(&unit_text(20)) else {
        return Err(InvalidBoardError::new(text));
    };
    for x in 0..9 {
        let square = Square::new(9 - x, rank);
        let index = usize::try_from(x * 2 + 1).unwrap_or_default();
        match string_to_piece_type(&unit_text(index + 1)) {
            Some(kind) => {
                let color = if unit_text(index) == "v" {
                    Color::White
                } else {
                    Color::Black
                };
                board.set(square, Piece::new(color, kind));
            }
            None => {
                board.remove(square);
            }
        }
    }
    Ok(())
}

/// 指し手の節の木と今の手。tsshogi の `Record` の今の手の動き（`goto`・`append`）を写す。
///
/// tsshogi の `goto` は、分岐ごとに最後に足したか選んだ子（`activeBranch`）を辿る。木はそれを持たないので、ここに持つ。
/// 局面は tsshogi と同じく、進むときに指し、戻るときに `undo_move` で戻す。
struct Tree {
    record: Record,
    current: NodeId,
    position: Position,
    active_children: HashMap<NodeId, NodeId>,
}

impl Tree {
    fn new(initial_position: Position, comment: &str, bookmark: &str) -> Self {
        let mut record = Record::new(initial_position.clone());
        let current = record.first().id();
        if let Some(mut first) = record.node_mut(current) {
            first.set_comment(comment);
            first.set_bookmark(bookmark);
        }
        Self {
            record,
            current,
            position: initial_position,
            active_children: HashMap::new(),
        }
    }

    fn current_ply(&self) -> usize {
        self.record.node(self.current).map_or(0, |node| node.ply())
    }

    fn current_move(&self) -> Option<Move> {
        match self.record.node(self.current)?.recorded_move() {
            MoveOrSpecialMove::Move(played) => Some(*played),
            MoveOrSpecialMove::Special(_) => None,
        }
    }

    fn go_back(&mut self) -> bool {
        let Some(prev) = self.record.node(self.current).and_then(|node| node.prev()) else {
            return false;
        };
        if let Some(played) = self.current_move() {
            self.position.undo_move(played);
        }
        self.current = prev.id();
        true
    }

    fn go_forward(&mut self) -> bool {
        let Some(first_child) = self.record.node(self.current).and_then(|node| node.next()) else {
            return false;
        };
        self.current = self
            .active_children
            .get(&self.current)
            .copied()
            .unwrap_or(first_child.id());
        if let Some(played) = self.current_move() {
            self.position.do_move(played, FORCED);
        }
        true
    }

    /// 今の手から、選んだ子を辿って手数 `ply` まで動く。行けるところまで行く。
    fn goto(&mut self, ply: usize) {
        while ply < self.current_ply() {
            if !self.go_back() {
                break;
            }
        }
        while ply > self.current_ply() {
            if !self.go_forward() {
                break;
            }
        }
    }

    /// 今の手の次に手を足し、足した手（同じ手が既にあればその手）を今の手にする。指せなければ何も変えない。
    fn append(&mut self, recorded_move: MoveOrSpecialMove, option: DoMoveOption) {
        let mut position = self.position.clone();
        if let MoveOrSpecialMove::Move(played) = recorded_move {
            if !position.do_move(played, option) {
                return;
            }
        }
        let Some(appended) = self
            .record
            .append_after(self.current, recorded_move, option)
        else {
            return;
        };
        if let Some(parent) = self.record.node(appended).and_then(|node| node.prev()) {
            self.active_children.insert(parent.id(), appended);
        }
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

    fn set_bookmark(&mut self, bookmark: &str) {
        if let Some(mut current) = self.record.node_mut(self.current) {
            current.set_bookmark(bookmark);
        }
    }

    fn set_elapsed_ms_from(&mut self, text: &str) {
        if let Some(elapsed_ms) = parse_move_time(text) {
            if let Some(mut current) = self.record.node_mut(self.current) {
                current.set_elapsed_ms(elapsed_ms);
            }
        }
    }

    /// KIF の指し手の行。読める指し手でなければ、名前だけの特殊な指し手として読む。
    fn read_move(&mut self, line: &str) -> Result<MoveLine, InvalidKakinokiReason> {
        if let Some(regular) = parse_regular_move(line) {
            self.read_regular_move(line, &regular)?;
            return Ok(MoveLine::Read);
        }
        let Some(special) = parse_special_move(line) else {
            return Err(InvalidKakinokiReason::Move(InvalidMoveError::new(line)));
        };
        // tsshogi と同じく、手数 0 も読み、開始局面の次に足す。
        self.goto(special.number.saturating_sub(1));
        let recorded: SpecialMove = match special_move_type_of(special.name) {
            Some(kind) => special_move(kind).into(),
            None => any_special_move(special.name).into(),
        };
        self.append(recorded.into(), DoMoveOption::default());
        self.set_elapsed_ms_from(special.rest);
        Ok(if starts_like_a_move(special.name) {
            MoveLine::Unreadable
        } else {
            MoveLine::Read
        })
    }

    fn read_regular_move(
        &mut self,
        line: &str,
        regular: &RegularMoveLine<'_>,
    ) -> Result<(), InvalidKakinokiReason> {
        if regular.number == 0 {
            return Err(InvalidKakinokiReason::MoveNumber(
                InvalidMoveNumberError::new(line),
            ));
        }
        self.goto(regular.number - 1);
        let to = match regular.to {
            Destination::Same => match self.current_move() {
                Some(previous) => previous.to(),
                None => {
                    return Err(InvalidKakinokiReason::Destination(
                        InvalidDestinationError::new(line),
                    ))
                }
            },
            Destination::Square(square) => square,
        };
        let from = match regular.from {
            Origin::Drop => match string_to_piece_type(regular.piece) {
                Some(kind) => MoveFrom::Drop(kind),
                None => return Err(InvalidKakinokiReason::Move(InvalidMoveError::new(line))),
            },
            Origin::Square(square) => MoveFrom::Square(square),
        };
        let Some(mut played) = self.position.create_move(from, to) else {
            return Err(InvalidKakinokiReason::Move(InvalidMoveError::new(line)));
        };
        if regular.promote {
            played = played.with_promote();
        }
        self.append(played.into(), FORCED);
        self.set_elapsed_ms_from(regular.rest);
        Ok(())
    }

    /// KI2 の指し手の行。1手でも読めなければ、読めた手も足さずに読めない行とする（tsshogi と同じ）。
    fn read_move2(&mut self, line: &str) -> Result<(), InvalidKakinokiReason> {
        let (moves, error) = parse_moves(&self.position, line, self.current_move());
        if let Some(error) = error {
            return Err(InvalidKakinokiReason::Move(error));
        }
        for played in moves {
            self.append(played.into(), FORCED);
        }
        Ok(())
    }

    /// KI2 の `変化：` の後ろ。その手数の1つ前へ戻る。
    fn read_branch(&mut self, text: &str) -> Result<(), InvalidKakinokiReason> {
        let invalid = || InvalidKakinokiReason::MoveNumber(InvalidMoveNumberError::new(text));
        let digits = leading_digits(text.trim_start_matches(' '));
        if digits.is_empty() {
            return Err(invalid());
        }
        let number = parse_count(digits);
        if number == 0 || number > self.current_ply().saturating_add(1) {
            return Err(invalid());
        }
        self.goto(number - 1);
        Ok(())
    }

    /// KI2 の `まで` の行の終局の句。勝ち負けの句から特殊な指し手を決め、知らない句は名前だけの特殊な指し手にする。
    fn read_end_of_game(&mut self, text: &str) {
        let clean: String = text.chars().filter(|c| !is_js_space(*c)).collect();
        // 末尾の `勝ち` は `時間切れにより…の勝ち` と `反則勝ち` にも当たるので、最後に見る。
        let kind = if clean.starts_with("時間切れ") {
            Some(SpecialMoveType::Timeout)
        } else if clean.ends_with("反則勝ち") {
            Some(SpecialMoveType::FoulWin)
        } else if clean.ends_with("反則負け") {
            Some(SpecialMoveType::FoulLose)
        } else if clean.ends_with("入玉勝ち") {
            Some(SpecialMoveType::EnteringOfKing)
        } else if clean.ends_with("勝ち") {
            Some(SpecialMoveType::Resign)
        } else {
            special_move_type_of(&clean)
        };
        let recorded: SpecialMove = match kind {
            Some(kind) => special_move(kind).into(),
            None => any_special_move(clean).into(),
        };
        self.append(recorded.into(), DoMoveOption::default());
    }
}

/// KIF の指し手の行を読んだ結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MoveLine {
    /// 指し手か、特殊な指し手として読んだ。
    Read,
    /// 指し手の形で書かれているが読めず、tsshogi と同じく、その字を名前にした名前だけの特殊な指し手にした。
    Unreadable,
}

/// 指し手の書き方で始まるか（数字・`同`・手番の記号）。終局の語と `封じ手` などの名前は、この字で始まらない。
fn starts_like_a_move(name: &str) -> bool {
    name.chars().next().is_some_and(|first| {
        first.is_ascii_digit()
            || ('０'..='９').contains(&first)
            || matches!(first, '同' | '▲' | '△' | '▼' | '▽' | '☗' | '☖')
    })
}

/// 終局の語の特殊な指し手の種類。KIF の指し手の行と KI2 の `まで` の行が使う（R-KIF-007 の 12 語と `詰`）。
///
/// DIFF-019: tsshogi は語の表を普通のオブジェクトで引き、`toString` などに `Object.prototype` の関数を返す。
/// ここはその語を、名前だけの特殊な指し手にする。
fn special_move_type_of(word: &str) -> Option<SpecialMoveType> {
    let kind = match word {
        "中断" => SpecialMoveType::Interrupt,
        "投了" => SpecialMoveType::Resign,
        "持将棋" => SpecialMoveType::Impass,
        "千日手" => SpecialMoveType::RepetitionDraw,
        "詰み" | "詰" => SpecialMoveType::Mate,
        "不詰" => SpecialMoveType::NoMate,
        "切れ負け" => SpecialMoveType::Timeout,
        "反則勝ち" => SpecialMoveType::FoulWin,
        "反則負け" => SpecialMoveType::FoulLose,
        "入玉勝ち" => SpecialMoveType::EnteringOfKing,
        "不戦勝" => SpecialMoveType::WinByDefault,
        "不戦敗" => SpecialMoveType::LoseByDefault,
        _ => return None,
    };
    Some(kind)
}

enum Destination {
    Square(Square),
    Same,
}

enum Origin {
    Square(Square),
    Drop,
}

/// KIF の指し手の行を読んだもの。tsshogi の `moveRegExp` の組。
struct RegularMoveLine<'a> {
    number: usize,
    to: Destination,
    piece: &'a str,
    promote: bool,
    from: Origin,
    /// 指し手の後ろ。消費時間を探す。
    rest: &'a str,
}

/// KIF の駒の名前。tsshogi の `moveRegExp` が並べる順。
const MOVE_PIECE_NAMES: [&str; 19] = [
    "王", "玉", "飛", "龍", "竜", "角", "馬", "金", "銀", "成銀", "全", "桂", "成桂", "圭", "香",
    "成香", "杏", "歩", "と",
];

/// `^ *([0-9]+) +[▲△▼▽]?(升|同　*)(駒)　*(成?)(打|\([1-9][1-9]\)) *([^ ].*|$)`。当たらなければ `None`。
fn parse_regular_move(line: &str) -> Option<RegularMoveLine<'_>> {
    let (number, rest) = parse_move_number(line)?;
    let rest = rest.strip_prefix(['▲', '△', '▼', '▽']).unwrap_or(rest);
    let (to, rest) = if let Some(after) = rest.strip_prefix('同') {
        (Destination::Same, after.trim_start_matches('\u{3000}'))
    } else {
        let mut chars = rest.chars();
        let file = chars.next().filter(|c| ('１'..='９').contains(c))?;
        let rank = chars.next().filter(|c| "一二三四五六七八九".contains(*c))?;
        let square = Square::new(
            string_to_number(&file.to_string())?,
            string_to_number(&rank.to_string())?,
        );
        (Destination::Square(square), chars.as_str())
    };
    let piece = MOVE_PIECE_NAMES
        .iter()
        .find(|name| rest.starts_with(**name))?;
    let rest = rest[piece.len()..].trim_start_matches('\u{3000}');
    let (promote, rest) = match rest.strip_prefix('成') {
        Some(after) => (true, after),
        None => (false, rest),
    };
    let (from, rest) = if let Some(after) = rest.strip_prefix('打') {
        (Origin::Drop, after)
    } else {
        let [b'(', file @ b'1'..=b'9', rank @ b'1'..=b'9', b')', ..] = *rest.as_bytes() else {
            return None;
        };
        let file = i32::from(file - b'0');
        let rank = i32::from(rank - b'0');
        (Origin::Square(Square::new(file, rank)), rest.get(4..)?)
    };
    Some(RegularMoveLine {
        number,
        to,
        piece,
        promote,
        from,
        rest: tail_after_spaces(rest),
    })
}

/// KIF の特殊な指し手の行を読んだもの。tsshogi の `specialMoveRegExp` の組。
struct SpecialMoveLine<'a> {
    number: usize,
    name: &'a str,
    rest: &'a str,
}

/// `^ *([0-9]+) +([^ 　]+) *([^ ].*|$)`。当たらなければ `None`。
fn parse_special_move(line: &str) -> Option<SpecialMoveLine<'_>> {
    let (number, rest) = parse_move_number(line)?;
    let name_end = rest.find([' ', '\u{3000}']).unwrap_or(rest.len());
    if name_end == 0 {
        return None;
    }
    Some(SpecialMoveLine {
        number,
        name: &rest[..name_end],
        rest: tail_after_spaces(&rest[name_end..]),
    })
}

/// `^ *([0-9]+) +`。手数と、その後の空白の後ろを返す。
fn parse_move_number(line: &str) -> Option<(usize, &str)> {
    let rest = line.trim_start_matches(' ');
    let digits = leading_digits(rest);
    let after = &rest[digits.len()..];
    let after_spaces = after.trim_start_matches(' ');
    if digits.is_empty() || after_spaces.len() == after.len() {
        return None;
    }
    Some((parse_count(digits), after_spaces))
}

fn leading_digits(s: &str) -> &str {
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    &s[..end]
}

/// 半角の数字の並びを数にする。tsshogi は `Number` で読み、手数より大きければ行けるところまで行くので、大きすぎる数は
/// 上限に揃えてよい。
fn parse_count(digits: &str) -> usize {
    digits.bytes().fold(0usize, |count, digit| {
        count
            .saturating_mul(10)
            .saturating_add(usize::from(digit - b'0'))
    })
}

/// ` *([^ ].*|$)`: 半角の空白を除き、その後ろを行末までか、2字目以降の最初の改行の字の前まで返す。
/// JS の `.` は改行の字（`\n`・`\r`・U+2028・U+2029）に当たらない。
fn tail_after_spaces(s: &str) -> &str {
    let s = s.trim_start_matches(' ');
    let mut chars = s.char_indices();
    if chars.next().is_none() {
        return s;
    }
    let end = chars
        .find(|(_, c)| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'))
        .map_or(s.len(), |(index, _)| index);
    &s[..end]
}

/// KIF の消費時間 `( 分:秒/合計)` を探し、1手の時間をミリ秒で返す。tsshogi の `timeRegExp` と同じく、最初に当たる所を読む。
fn parse_move_time(text: &str) -> Option<f64> {
    text.match_indices('(').find_map(|(start, _)| {
        let rest = text[start + 1..].trim_start_matches(' ');
        let minutes = leading_digits(rest);
        let rest = rest[minutes.len()..].strip_prefix(':')?;
        let seconds = leading_digits(rest);
        let rest = rest[seconds.len()..].strip_prefix('/')?;
        if minutes.is_empty() || seconds.is_empty() {
            return None;
        }
        rest.trim_start_matches(|c: char| c.is_ascii_digit() || c == ':' || c == ' ')
            .strip_prefix(')')?;
        // tsshogi は `Number.parseInt` で読む。Node の `parseInt` は f64 へ正しく丸め、ここで読んだ数と同じになる。
        let minutes: f64 = minutes.parse().ok()?;
        let seconds: f64 = seconds.parse().ok()?;
        Some((minutes * 60.0 + seconds) * 1e3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piece::PieceType;

    // DIFF-003: tsshogi は語の表を普通のオブジェクトで引くので、これらの語には `Object.prototype` の関数を返す。
    // 見出しのキーではないので、Rust は `None` を返す。
    #[test]
    fn names_of_object_prototype_are_not_metadata_keys() {
        for name in ["toString", "__proto__", "constructor", "hasOwnProperty"] {
            assert_eq!(kakinoki_to_metadata_key(name), None, "{name}");
        }
    }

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
    fn unknown_lines_are_skipped_and_returned_with_their_line_numbers() {
        let data =
            "知らない行\r\n先手：A\r\n   1 ７六歩(77)\r\nｘｙｚ\r\n   2 ３四歩(33)\r\n\r\n最後の行";
        let imported = import_kif(data).unwrap();
        assert_eq!(
            skipped(&imported),
            vec![(1, "知らない行"), (4, "ｘｙｚ"), (7, "最後の行")]
        );
        assert_eq!(imported.record.iter().count(), 3);
    }

    #[test]
    fn decoration_and_blank_lines_are_not_reported_as_skipped() {
        let data = [
            "# コメント",
            "   ",
            "\u{3000}",
            "  ９ ８ ７ ６ ５ ４ ３ ２ １",
            "+---------------------------+",
            "手数----指手---------消費時間--",
            "   1 ７六歩(77)",
            "変化：1手",
            "まで1手で中断",
            "手数＝1  ７六歩(77)  まで",
        ]
        .join("\n");
        assert_eq!(skipped(&import_kif(&data).unwrap()), vec![]);
    }

    #[test]
    fn an_unread_handicap_name_is_reported_when_nothing_else_gives_the_start_position() {
        let data = "手合割：ニ枚落ち\n知らない行\n   1 ７六歩(77)";
        let imported = import_kif(data).unwrap();
        assert_eq!(
            skipped(&imported),
            vec![(1, "手合割：ニ枚落ち"), (2, "知らない行")]
        );
        assert_eq!(
            imported.record.initial_position().sfen(),
            InitialPositionSfen::STANDARD
        );

        let without_moves = import_ki2("手合割：詰将棋\n先手の持駒：飛").unwrap();
        assert_eq!(skipped(&without_moves), vec![(1, "手合割：詰将棋")]);
    }

    #[test]
    fn an_unread_handicap_name_is_not_reported_when_a_board_or_a_known_name_gives_the_start_position(
    ) {
        let board = [
            "手合割：詰将棋",
            "|v香 ・ ・ ・ ・ ・ ・ ・ ・|一",
            "| ・ ・ ・ ・ ・ ・ ・ ・ ・|二",
            "   1 ９二飛打",
        ]
        .join("\n");
        assert_eq!(skipped(&import_kif(&board).unwrap()), vec![]);
        let named = import_kif("手合割：詰将棋\n手合割：平手\n   1 ７六歩(77)").unwrap();
        assert_eq!(skipped(&named), vec![]);
    }

    #[test]
    fn a_kif_move_line_written_like_a_move_but_unreadable_is_reported_and_kept_as_a_named_special_move(
    ) {
        let data = "   1 ７六歩(77)\n   2 ３四步(33)\n   3 76歩(77)\n   4 同　xx\n   5 封じ手\n   6 トライ";
        let imported = import_kif(data).unwrap();
        assert_eq!(
            skipped(&imported),
            vec![
                (2, "   2 ３四步(33)"),
                (3, "   3 76歩(77)"),
                (4, "   4 同　xx")
            ]
        );
        let second = imported.record.first().next().unwrap().next().unwrap();
        assert_eq!(
            second.recorded_move(),
            &MoveOrSpecialMove::Special(any_special_move("３四步(33)").into())
        );
    }

    #[test]
    fn a_carriage_return_at_the_end_of_the_last_line_is_kept() {
        let imported = import_kif("先手：A\r\n後手：B\r").unwrap();
        let metadata = imported.record.metadata();
        assert_eq!(
            metadata.standard_metadata(RecordMetadataKey::BlackName),
            Some("A")
        );
        assert_eq!(
            metadata.standard_metadata(RecordMetadataKey::WhiteName),
            Some("B\r")
        );
    }

    #[test]
    fn ki2_reports_unknown_lines_too() {
        let imported = import_ki2("▲７六歩\n７六歩\n△３四歩").unwrap();
        assert_eq!(skipped(&imported), vec![(2, "７六歩")]);
    }

    #[test]
    fn the_line_number_of_an_unreadable_line_is_returned() {
        let error = import_kif("先手：A\n   1 ７六歩(77)\n   2 ３四歩(34)").unwrap_err();
        assert_eq!(error.line_number, 3);
        assert_eq!(
            error.reason,
            InvalidKakinokiReason::Move(InvalidMoveError::new("   2 ３四歩(34)"))
        );
        assert_eq!(error.to_string(), "Invalid move:    2 ３四歩(34)");
    }

    #[test]
    fn moves_after_a_sealed_move_are_read_as_its_branch() {
        let data = "   1 ７六歩(77)\n   2 封じ手\n   3 ３四歩(33)\n   4 ２六歩(27)";
        let record = import_kif(data).unwrap().record;
        let sealed = record.first().next().unwrap().next().unwrap();
        assert_eq!(
            sealed.recorded_move(),
            &MoveOrSpecialMove::Special(any_special_move("封じ手").into())
        );
        assert!(sealed.next().is_none());
        let branch = sealed.branch().unwrap();
        assert_eq!((branch.ply(), branch.branch_index()), (2, 1));
        assert_eq!(branch.next().unwrap().ply(), 3);
    }

    /// 開始局面 `sfen` から、升 `removed` の駒を除き、後手番にした SFEN。
    fn without(sfen: &str, removed: &[(i32, i32)]) -> String {
        let position = Position::from_sfen(sfen).unwrap();
        let mut board = position.board().clone();
        for (file, rank) in removed {
            assert!(board.remove(Square::new(*file, *rank)).is_some());
        }
        Position::from_parts(board, Color::White, Hand::new(), Hand::new()).sfen()
    }

    // DIFF-012: tsshogi はこの5種の手合割の行を黙って無視し、平手の盤・先手番で読む。Rust は spec/40-handicap.md の
    // 配置で読み、上手（後手）から指す。
    #[test]
    fn the_five_handicaps_unknown_to_tsshogi_are_read_with_the_layout_of_the_spec() {
        let two = InitialPositionSfen::HANDICAP_2PIECES;
        let four = InitialPositionSfen::HANDICAP_4PIECES;
        let six = InitialPositionSfen::HANDICAP_6PIECES;
        let cases = [
            ("三枚落ち", without(two, &[(1, 1)])),
            ("五枚落ち", without(four, &[(8, 1)])),
            ("左五枚落ち", without(four, &[(2, 1)])),
            ("右七枚落ち", without(six, &[(7, 1)])),
            ("左七枚落ち", without(six, &[(3, 1)])),
        ];
        for (name, expected) in cases {
            let data = format!("手合割：{name}\n   1 ５二玉(51)");
            let record = import_kif(&data).unwrap().record;
            assert_eq!(record.initial_position().sfen(), expected, "{name}");
            let first = record.first().next().unwrap();
            match first.recorded_move() {
                MoveOrSpecialMove::Move(played) => assert_eq!(played.color(), Color::White),
                other => panic!("{name}: {other:?}"),
            }
            let ki2 = import_ki2(&format!("手合割：{name}\n△５二玉"))
                .unwrap()
                .record;
            assert_eq!(ki2.initial_position().sfen(), expected, "{name}");
        }
    }

    // DIFF-019: tsshogi は見出しのキー・終局の語・持ち駒の枚数を普通のオブジェクトで引き、`toString` などに
    // `Object.prototype` の関数を返す。その関数を見出しのキーや特殊な指し手の種類にし、枚数は NaN になる。Rust は、
    // 知らない見出しのキーと名前だけの特殊な指し手にし、枚数は書いていないときと同じく 1 枚にする。
    #[test]
    fn names_of_object_prototype_are_read_as_unknown_keys_named_special_moves_and_one_piece() {
        for name in ["toString", "__proto__", "constructor", "hasOwnProperty"] {
            let kif = import_kif(&format!("{name}：x\n   1 {name}"))
                .unwrap()
                .record;
            assert_eq!(kif.metadata().custom_metadata(name), Some("x"), "{name}");
            assert_eq!(kif.metadata().standard_metadata_keys().count(), 0);
            let named = MoveOrSpecialMove::Special(any_special_move(name).into());
            assert_eq!(moves_of(&kif), vec![(1, named.clone())], "{name}");

            let ki2 = import_ki2(&format!("▲７六歩\nまで1手で{name}"))
                .unwrap()
                .record;
            assert_eq!(moves_of(&ki2)[1], (2, named), "{name}");

            let hand = import_kif(&format!("先手の持駒：歩{name}")).unwrap().record;
            assert_eq!(
                hand.initial_position().black_hand().count(PieceType::Pawn),
                1
            );
        }
    }

    // DIFF-023: tsshogi は読み終えて開始局面まで戻すときに、自分の駒を取る手を戻して局面がずれる。
    #[test]
    fn a_new_cursor_starts_from_the_initial_position_even_after_an_invalid_capture() {
        let kif = "手合割：平手\n手数----指手---------消費時間--\n   1 ２七飛(28)\n   2 ３四歩(33)\n   3 ２六歩(27)\n";
        let record = import_kif(kif).unwrap().record;
        let cursor = crate::record::RecordCursor::new(&record);
        assert_eq!(cursor.position(), record.initial_position());
        assert_eq!(cursor.moves(&record).map(|moves| moves.len()), Some(4));
    }
}
