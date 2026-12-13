//! 棋譜の USEN（Url Safe sfen-Extended Notation）の読み書き（tsshogi の `Record.usen`・`Record.newByUSEN`）。
//!
//! USEN は、開始局面の欄の後ろに、`~` で区切った手順の欄を並べる。手順の欄は `.` で3つに分け、手順が始まる前の手数・
//! 3字ずつの指し手・終わりの字（`r` 投了、`t` 切れ負け、`j` 持将棋など、`p` 中断）を書く。指し手の3字は、移動元と
//! 移動先の番号と成りを1つの数にした base36。
//!
//! 形の理由は `docs/decisions.md` の「USEN を読み書きすること」にある。

use super::usi::lines_with_unread;
use super::{ImportedRecord, Node, NodeId, Record, RecordCursor, RecordEditError};
use crate::helpers::string::is_js_space;
use crate::moves::{special_move, Move, MoveFrom, MoveOrSpecialMove, SpecialMove, SpecialMoveType};
use crate::piece::PieceType;
use crate::position::{DoMoveOption, InitialPositionSfen, Position};
use crate::square::Square;
use std::error::Error;
use std::fmt;
use std::ops::Range;

/// USEN を棋譜として読めなかった理由。tsshogi の `newByUSEN` が返す `Error` の文を `Display` に持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InvalidUsenError {
    /// `~` で区切った欄が2つに足りない。
    TooFewSections,
    /// 開始局面の欄を SFEN として読めない。
    InvalidSfen,
    /// 手順の欄の手数に、数字が1つも無い。
    InvalidPly,
    /// 手順の欄に `.` が無く、指し手の部分が無い。tsshogi は `TypeError` を投げる（DIFF-026）。
    MissingMoves,
    /// 指し手の3字から手を作れない。移動元に駒が無い、または移動元の番号が升にも持ち駒の種類にも当たらない（DIFF-027）。
    InvalidMove,
    /// ノードの数が、[`super::NodeId`] の添字で数えられる上限に達した。
    TooManyNodes,
}

impl fmt::Display for InvalidUsenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooFewSections => "USEN must have at least 2 sections.",
            Self::InvalidSfen => "Invalid SFEN in USEN.",
            Self::InvalidPly => "Invalid USEN ply format.",
            Self::MissingMoves => "USEN section must have moves.",
            Self::InvalidMove => "Invalid move in USEN.",
            Self::TooManyNodes => "Too many nodes in USEN.",
        })
    }
}

impl Error for InvalidUsenError {}

// 読んだ手は、確認せずに指して足す（tsshogi の `newByUSEN` と同じ）。
const FORCED: DoMoveOption = DoMoveOption {
    ignore_validation: true,
};

impl RecordCursor {
    /// 棋譜 `record` の USEN と、今のノードが入る手順の欄の番号（最初の欄が 0）。tsshogi の `Record.usen`。
    ///
    /// 開始局面が平手なら開始局面の欄を空にし、そうでなければ SFEN の末尾の ` 1` を除き、`/`・空白・`+` を `_`・`.`・`z`
    /// に替えて書く。手順の欄は、全部のノードを [`Record::iter`] の順に辿り、手数が1つずつ続かない所で切る。
    /// 今のノードが開始局面のノードなら、番号は 0。
    ///
    /// DIFF-025: tsshogi は、欄を替えても前の欄の終わりの字を持ち越し、特殊な指し手の次の兄弟を同じ欄の続きに書く。
    /// oxshogi は欄ごとに終わりの字を書き、特殊な指し手の後ろの兄弟を新しい欄にする。
    ///
    /// `record` が今のノードを持たなければ `None`。
    pub fn usen(&self, record: &Record) -> Option<(String, usize)> {
        record.node(self.current())?;
        let mut usen = position_section(record.initial_position());
        let mut moves = String::from("0.");
        let mut end_mark = "";
        let mut last_ply = 0;
        let mut section = 0;
        let mut current_section = 0;
        for node in record.iter().skip(1) {
            let ply = node.ply();
            if ply != last_ply + 1 {
                push_section(&mut usen, &moves, end_mark);
                moves = format!("{}.", ply - 1);
                end_mark = "";
                section += 1;
            }
            if node.id() == self.current() {
                current_section = section;
            }
            last_ply = ply;
            match node.recorded_move() {
                MoveOrSpecialMove::Move(played) => moves.push_str(&move_text(*played)),
                MoveOrSpecialMove::Special(special) => end_mark = end_mark_of(special),
            }
        }
        push_section(&mut usen, &moves, end_mark);
        Some((usen, current_section))
    }
}

fn push_section(usen: &mut String, moves: &str, end_mark: &str) {
    usen.push('~');
    usen.push_str(moves);
    usen.push('.');
    usen.push_str(end_mark);
}

// 開始局面の欄。平手なら空。
fn position_section(position: &Position) -> String {
    let sfen = position.sfen();
    if sfen == InitialPositionSfen::STANDARD {
        return String::new();
    }
    sfen.strip_suffix(" 1")
        .unwrap_or(&sfen)
        .replace('/', "_")
        .replace(' ', ".")
        .replace('+', "z")
}

// 特殊な指し手の終わりの字。表に無い種類は全部中断の `p`（tsshogi と同じ）。
fn end_mark_of(special: &SpecialMove) -> &'static str {
    let kind = match special {
        SpecialMove::Predefined(predefined) => Some(predefined.kind()),
        SpecialMove::Any(_) => None,
    };
    match kind {
        Some(SpecialMoveType::Resign) => "r",
        Some(SpecialMoveType::Timeout) => "t",
        Some(SpecialMoveType::MaxMoves | SpecialMoveType::Impass | SpecialMoveType::Draw) => "j",
        _ => "p",
    }
}

// 持ち駒を打つ手の移動元の番号。盤の升は 0〜80 で、その後ろに駒の種類を並べる。
fn drop_number(kind: PieceType) -> i64 {
    81 + match kind {
        PieceType::PromPawn => 2,
        PieceType::PromLance => 3,
        PieceType::PromKnight => 4,
        PieceType::PromSilver => 5,
        PieceType::Horse => 6,
        PieceType::Dragon => 7,
        PieceType::King => 8,
        PieceType::Gold => 9,
        PieceType::Pawn => 10,
        PieceType::Lance => 11,
        PieceType::Knight => 12,
        PieceType::Silver => 13,
        PieceType::Bishop => 14,
        PieceType::Rook => 15,
    }
}

fn drop_kind(number: i64) -> Option<PieceType> {
    PIECE_TYPES_IN_DROP_ORDER
        .into_iter()
        .find(|&kind| drop_number(kind) == number)
}

const PIECE_TYPES_IN_DROP_ORDER: [PieceType; 14] = [
    PieceType::PromPawn,
    PieceType::PromLance,
    PieceType::PromKnight,
    PieceType::PromSilver,
    PieceType::Horse,
    PieceType::Dragon,
    PieceType::King,
    PieceType::Gold,
    PieceType::Pawn,
    PieceType::Lance,
    PieceType::Knight,
    PieceType::Silver,
    PieceType::Bishop,
    PieceType::Rook,
];

// 升の番号。9一が 0 でなく、1一が 0 で筋が先に増える（tsshogi の `(rank - 1) * 9 + (file - 1)`）。
fn square_number(square: Square) -> i64 {
    (i64::from(square.rank()) - 1) * 9 + (i64::from(square.file()) - 1)
}

// 指し手の3字。盤の外の升を持つ手では負の数や4字以上になり、tsshogi の `toString(36)` と `padStart(3, "0")` と同じに書く。
fn move_text(played: Move) -> String {
    let from = match played.from() {
        MoveFrom::Square(square) => square_number(square),
        MoveFrom::Drop(kind) => drop_number(kind),
    };
    let number = (from * 81 + square_number(played.to())) * 2 + i64::from(played.promote());
    let digits = to_base36(number);
    let padding = 3usize.saturating_sub(digits.len());
    format!("{}{digits}", "0".repeat(padding))
}

fn to_base36(number: i64) -> String {
    let mut magnitude = number.unsigned_abs();
    let mut digits = Vec::new();
    loop {
        let digit = u32::try_from(magnitude % 36).unwrap_or(0);
        digits.push(char::from_digit(digit, 36).unwrap_or('0'));
        magnitude /= 36;
        if magnitude == 0 {
            break;
        }
    }
    if number < 0 {
        digits.push('-');
    }
    digits.iter().rev().collect()
}

/// USEN `data` を読み、棋譜と、手順の欄 `branch_index`（最初の欄が 0）の手数 `ply` のノードにいる今の手を返す。
/// tsshogi の `Record.newByUSEN`。
///
/// 開始局面の欄は [`RecordCursor::usen`] の置き換えを戻し、末尾に ` 1` を足して SFEN として読む。空なら平手。手順の欄は、
/// 今の手を手数の欄の手数へ動かし（[`RecordCursor::goto`]）、その局面で指し手を作って確認せずに足す（[`Record::append`]）。
/// 手数の欄と指し手の3字は、JS の `parseInt` と同じく、前の空白と符号を除いて読める所まで読む。終わりの字は、
/// `r`・`t`・`j`・`p` を投了・切れ負け・持将棋・中断として足し、ほかは足さない。
///
/// 今の手は、手順の欄 `branch_index` を読む間に、手を足した後・終わりの字を読んだ後・欄を読み終えた所（手も終わりの字も
/// 無い欄では、手数の欄で動いた所）のどれかで手数が `ply` だった、最後のノード。無ければ開始局面にいる。分岐点の選択は、tsshogi と同じく、最後に足した（同じ手なら選び直した）分岐を選ぶ。今の手へは、今の
/// 手順と合流するノードまで戻ってから、そのノードまでの分岐を選んで進む。tsshogi はこの進む手を確認して指し、確認で
/// 弾かれる手があると返らなくなる。oxshogi は確認せずに指して着く（DIFF-028）。
///
/// 読み飛ばした行は、手数の欄と指し手の3字で読まなかった空白でない字、`r`・`t`・`j`・`p` でない終わりの字、手順の欄の
/// 4つ目から後ろの部分を持つ行。
///
/// # Errors
///
/// 途中までの棋譜は返さない（tsshogi と同じ）。
///
/// - `~` で区切った欄が2つに足りない: [`InvalidUsenError::TooFewSections`]
/// - 開始局面の欄を読めない: [`InvalidUsenError::InvalidSfen`]
/// - 手数の欄に数字が無い: [`InvalidUsenError::InvalidPly`]
/// - 手順の欄に `.` が無い: [`InvalidUsenError::MissingMoves`]
/// - 指し手の3字から手を作れない: [`InvalidUsenError::InvalidMove`]
/// - ノードが多すぎる: [`InvalidUsenError::TooManyNodes`]
pub fn import_usen(
    data: &str,
    branch_index: usize,
    ply: usize,
) -> Result<(ImportedRecord, RecordCursor), InvalidUsenError> {
    let mut sections = data.split('~');
    let position_part = sections.next().unwrap_or_default();
    let mut sections = sections.peekable();
    if sections.peek().is_none() {
        return Err(InvalidUsenError::TooFewSections);
    }
    let sfen = position_part
        .replace('_', "/")
        .replace('.', " ")
        .replace('z', "+");
    let initial_position = if sfen.is_empty() {
        Position::new()
    } else {
        Position::from_sfen(&format!("{sfen} 1")).ok_or(InvalidUsenError::InvalidSfen)?
    };
    let record = Record::new(initial_position);
    let mut reader = UsenReader {
        cursor: RecordCursor::new(&record),
        record,
        target: None,
        unread: Vec::new(),
    };
    let mut section_start = position_part.len() + 1;
    for (index, section) in sections.enumerate() {
        let wanted_ply = (index == branch_index).then_some(ply);
        reader.read_section(section, section_start, wanted_ply)?;
        section_start += section.len() + 1;
    }
    let UsenReader {
        record,
        mut cursor,
        target,
        unread,
    } = reader;
    match target.and_then(|target| record.node(target)) {
        Some(target) if target.prev().is_some() => go_along_route(&mut cursor, &record, target),
        _ => {
            cursor.goto(&record, 0);
        }
    }
    let skipped_lines = lines_with_unread(data, &unread);
    Ok((
        ImportedRecord {
            record,
            skipped_lines,
        },
        cursor,
    ))
}

// 読んでいる途中の棋譜と今の手。
struct UsenReader {
    record: Record,
    cursor: RecordCursor,
    // 今の手にするノード。手順の欄 `branch_index` で手数が `ply` だった最後のノード。
    target: Option<NodeId>,
    // 読まなかった字の、`data` の中のバイトの範囲。
    unread: Vec<Range<usize>>,
}

impl UsenReader {
    // 手順の欄 `section`（`data` の中で `start` バイト目から）を読む。`wanted_ply` は、今の手を探す欄ならその手数。
    fn read_section(
        &mut self,
        section: &str,
        start: usize,
        wanted_ply: Option<usize>,
    ) -> Result<(), InvalidUsenError> {
        let mut parts = section.split('.');
        let ply_part = parts.next().unwrap_or_default();
        if !ply_part.bytes().any(|b| b.is_ascii_digit()) {
            return Err(InvalidUsenError::InvalidPly);
        }
        let parsed = parse_int(&ply_part.encode_utf16().collect::<Vec<_>>(), 10);
        // `0x` のように数にならなかった欄は、tsshogi と同じく今の手を動かさず、欄の全部を読まなかった字にする。
        let read_units = if parsed.value.is_some() {
            parsed.read_units
        } else {
            0
        };
        self.mark_unread_after(ply_part, start, read_units);
        if let Some(to) = parsed.value {
            // tsshogi の `goto` は、負の手数で開始局面へ、末端より先の手数で末端へ動く。NaN では動かない。
            let to = usize::try_from(to).unwrap_or(if to < 0 { 0 } else { usize::MAX });
            self.cursor.goto(&self.record, to);
        }
        let moves_start = start + ply_part.len() + 1;
        let moves = parts.next().ok_or(InvalidUsenError::MissingMoves)?;
        self.read_moves(moves, moves_start, wanted_ply)?;
        if let Some(end_mark) = parts.next() {
            let end_start = moves_start + moves.len() + 1;
            let kind = match end_mark {
                "r" => Some(SpecialMoveType::Resign),
                "t" => Some(SpecialMoveType::Timeout),
                "j" => Some(SpecialMoveType::Impass),
                "p" => Some(SpecialMoveType::Interrupt),
                _ => None,
            };
            match kind {
                Some(kind) => self.append(SpecialMove::from(special_move(kind)))?,
                None => self.unread.push(end_start..end_start + end_mark.len()),
            }
            // 4つ目から後ろの部分。tsshogi は読まない。
            let rest_start = end_start + end_mark.len();
            let section_end = start + section.len();
            if rest_start < section_end {
                self.unread.push(rest_start..section_end);
            }
        }
        self.note_target(wanted_ply);
        Ok(())
    }

    // 指し手の部分（`data` の中で `start` バイト目から）。tsshogi は UTF-16 の単位で3つずつ切る。
    fn read_moves(
        &mut self,
        moves: &str,
        start: usize,
        wanted_ply: Option<usize>,
    ) -> Result<(), InvalidUsenError> {
        let units: Vec<u16> = moves.encode_utf16().collect();
        let byte_of_unit = byte_offsets_of_units(moves);
        for (at, chunk) in units.chunks(3).enumerate() {
            let parsed = parse_int(chunk, 36);
            let read_end = at * 3 + parsed.read_units;
            let chunk_end = at * 3 + chunk.len();
            if read_end < chunk_end {
                let byte = |unit: usize| byte_of_unit.get(unit).copied().unwrap_or(moves.len());
                self.unread
                    .push(start + byte(read_end)..start + byte(chunk_end));
            }
            let created = parsed
                .value
                .and_then(|number| move_of_number(self.cursor.position(), number))
                .ok_or(InvalidUsenError::InvalidMove)?;
            self.append(created)?;
            self.note_target(wanted_ply);
        }
        Ok(())
    }

    fn append(
        &mut self,
        recorded_move: impl Into<MoveOrSpecialMove>,
    ) -> Result<(), InvalidUsenError> {
        self.record
            .append(&mut self.cursor, recorded_move, FORCED)
            .map_err(|error| match error {
                RecordEditError::TooManyNodes => InvalidUsenError::TooManyNodes,
                _ => InvalidUsenError::InvalidMove,
            })
    }

    // 今の手の手数が `wanted_ply` なら、今のノードを今の手にするノードとして覚える。
    fn note_target(&mut self, wanted_ply: Option<usize>) {
        let Some(current) = self.record.node(self.cursor.current()) else {
            return;
        };
        if wanted_ply == Some(current.ply()) {
            self.target = Some(current.id());
        }
    }

    // `part`（`data` の中で `start` バイト目から）の、UTF-16 の単位で `read` 個より後ろを読まなかった字にする。
    fn mark_unread_after(&mut self, part: &str, start: usize, read: usize) {
        let from = byte_offsets_of_units(part)
            .get(read)
            .copied()
            .unwrap_or(part.len());
        if from < part.len() {
            self.unread.push(start + from..start + part.len());
        }
    }
}

// 文字列の UTF-16 の単位ごとの、その単位を含む字のバイトの位置。末尾に文字列の長さを置く。
fn byte_offsets_of_units(text: &str) -> Vec<usize> {
    let mut offsets = Vec::with_capacity(text.len() + 1);
    for (at, c) in text.char_indices() {
        for _ in 0..c.len_utf16() {
            offsets.push(at);
        }
    }
    offsets.push(text.len());
    offsets
}

/// JS の `parseInt` で読んだ数と、読んだ UTF-16 の単位の数（前の空白と符号を含む）。読めなければ数は `None`（NaN）。
struct ParsedInt {
    value: Option<i128>,
    read_units: usize,
}

// JS の `parseInt(text, radix)`。`radix` が 10 のときは、tsshogi が基数を渡さない呼び方と同じく `0x` で 16 進にする。
// 数は大きすぎれば飽和させる（手数にしか使わず、末端より先へ動くだけ）。
fn parse_int(units: &[u16], radix: u32) -> ParsedInt {
    let char_at = |at: usize| {
        units
            .get(at)
            .and_then(|&unit| char::from_u32(u32::from(unit)))
    };
    let mut at = 0;
    while char_at(at).is_some_and(is_js_space) {
        at += 1;
    }
    let mut negative = false;
    if let Some(sign @ ('+' | '-')) = char_at(at) {
        negative = sign == '-';
        at += 1;
    }
    let mut radix = radix;
    if radix == 10 && matches!(char_at(at), Some('0')) && matches!(char_at(at + 1), Some('x' | 'X'))
    {
        radix = 16;
        at += 2;
    }
    let digits_start = at;
    let mut value: i128 = 0;
    while let Some(digit) = char_at(at).and_then(|c| c.to_digit(radix)) {
        value = value
            .saturating_mul(i128::from(radix))
            .saturating_add(i128::from(digit));
        at += 1;
    }
    ParsedInt {
        value: (at > digits_start).then_some(if negative { -value } else { value }),
        read_units: at,
    }
}

// 指し手の数から、局面 `position` の手を作る（tsshogi の `Position.createMove`）。移動元の番号が 81 未満なら升、
// そうでなければ持ち駒の種類。どちらにも当たらなければ `None`（DIFF-027: tsshogi は駒の種類が `undefined` の手を作る）。
// 升の筋と段は、JS の `%` と `Math.floor` と同じに求め、負の数からは盤の外の升を作る。
fn move_of_number(position: &Position, number: i128) -> Option<Move> {
    let number = i64::try_from(number).ok()?;
    let from_number = number.div_euclid(162);
    let from = if from_number < 81 {
        MoveFrom::Square(square_of_number(from_number)?)
    } else {
        MoveFrom::Drop(drop_kind(from_number)?)
    };
    let to = square_of_number((number % 162).div_euclid(2))?;
    let created = position.create_move(from, to)?;
    Some(if number % 2 == 1 {
        created.with_promote()
    } else {
        created
    })
}

fn square_of_number(number: i64) -> Option<Square> {
    let file = i32::try_from(number % 9 + 1).ok()?;
    let rank = i32::try_from(number.div_euclid(9) + 1).ok()?;
    Some(Square::new(file, rank))
}

// 今の手を、開始局面から `target` までの手順の分岐を選んで `target` へ動かす。今の手順と合流するノードまで戻ってから進む
// （tsshogi の `newByUSEN` の最後）。
fn go_along_route(cursor: &mut RecordCursor, record: &Record, target: Node<'_>) {
    let mut route = vec![target];
    while let Some(prev) = route.last().and_then(Node::prev) {
        route.push(prev);
    }
    route.reverse();
    loop {
        let Some(current) = record.node(cursor.current()) else {
            return;
        };
        if route.get(current.ply()).map(Node::id) == Some(current.id()) {
            break;
        }
        if !cursor.go_back(record) {
            return;
        }
    }
    while let Some(next) = record
        .node(cursor.current())
        .and_then(|current| route.get(current.ply() + 1))
    {
        if !cursor.enter_appended(record, next.id()) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moves::any_special_move;

    const CHECKED: DoMoveOption = DoMoveOption {
        ignore_validation: false,
    };

    fn play(record: &mut Record, cursor: &mut RecordCursor, usi: &str) {
        let played = cursor.position().create_move_by_usi(usi).unwrap();
        record.append(cursor, played, FORCED).unwrap();
    }

    fn resign() -> SpecialMove {
        special_move(SpecialMoveType::Resign).into()
    }

    fn usis(record: &Record, cursor: &RecordCursor) -> Vec<String> {
        cursor
            .moves_before(record)
            .unwrap()
            .iter()
            .skip(1)
            .map(|node| match node.recorded_move() {
                MoveOrSpecialMove::Move(played) => played.usi(),
                MoveOrSpecialMove::Special(_) => "special".to_owned(),
            })
            .collect()
    }

    #[test]
    fn a_standard_record_has_an_empty_position_section_and_one_section_per_line() {
        let mut record = Record::default();
        let mut cursor = RecordCursor::new(&record);
        for usi in ["7g7f", "3c3d", "2g2f"] {
            play(&mut record, &mut cursor, usi);
        }
        cursor.goto(&record, 1);
        play(&mut record, &mut cursor, "8c8d");
        assert_eq!(
            cursor.usen(&record),
            Some(("~0.7ku2jm6y2.~1.36e.".to_owned(), 1))
        );
        cursor.goto(&record, 0);
        assert_eq!(cursor.usen(&record).unwrap().1, 0);
    }

    #[test]
    fn a_handicap_position_is_written_with_its_sfen_replaced() {
        let position = Position::from_sfen(InitialPositionSfen::HANDICAP_ROOK).unwrap();
        let record = Record::new(position);
        let cursor = RecordCursor::new(&record);
        assert_eq!(
            cursor.usen(&record).unwrap().0,
            "lnsgkgsnl_7b1_ppppppppp_9_9_9_PPPPPPPPP_1B5R1_LNSGKGSNL.w.-~0.."
        );
    }

    // DIFF-025: tsshogi は `~0.7ku2jm.r` と書き、投了の兄弟の３四歩を投了の前に置き、読み戻すと７六歩・３四歩・投了の1本になる。
    #[test]
    fn a_move_beside_a_special_move_starts_its_own_section() {
        let mut record = Record::default();
        let mut cursor = RecordCursor::new(&record);
        play(&mut record, &mut cursor, "7g7f");
        record.append(&mut cursor, resign(), CHECKED).unwrap();
        play(&mut record, &mut cursor, "3c3d");
        let (usen, branch_index) = cursor.usen(&record).unwrap();
        assert_eq!((usen.as_str(), branch_index), ("~0.7ku.r~1.2jm.", 1));
        let (read, _) = import_usen(&usen, 0, 0).unwrap();
        assert_eq!(read.record.iter().count(), 4);
    }

    // DIFF-025: tsshogi は `~0.7ku2jm6y2.~2..r~1.36e.r` と書き、投了の無い８四歩の分岐にも投了を書く。
    #[test]
    fn an_end_mark_is_not_carried_over_to_the_next_section() {
        let mut record = Record::default();
        let mut cursor = RecordCursor::new(&record);
        for usi in ["7g7f", "3c3d", "2g2f"] {
            play(&mut record, &mut cursor, usi);
        }
        cursor.goto(&record, 2);
        record.append(&mut cursor, resign(), CHECKED).unwrap();
        cursor.goto(&record, 1);
        play(&mut record, &mut cursor, "8c8d");
        let (usen, _) = cursor.usen(&record).unwrap();
        assert_eq!(usen, "~0.7ku2jm6y2.~2..r~1.36e.");
        let (read, _) = import_usen(&usen, 0, 0).unwrap();
        assert_eq!(read.record.iter().count(), record.iter().count());
    }

    #[test]
    fn special_moves_without_a_letter_are_written_as_interrupt() {
        let mut record = Record::default();
        let mut cursor = RecordCursor::new(&record);
        play(&mut record, &mut cursor, "7g7f");
        record
            .append(
                &mut cursor,
                SpecialMove::from(any_special_move("封じ手")),
                CHECKED,
            )
            .unwrap();
        assert_eq!(cursor.usen(&record).unwrap().0, "~0.7ku.p");
        for (kind, mark) in [
            (SpecialMoveType::Timeout, "t"),
            (SpecialMoveType::MaxMoves, "j"),
            (SpecialMoveType::Draw, "j"),
            (SpecialMoveType::FoulWin, "p"),
        ] {
            assert_eq!(end_mark_of(&special_move(kind).into()), mark);
        }
    }

    #[test]
    fn every_piece_type_in_hand_is_written_and_read_back_as_a_drop() {
        let empty = Position::from_sfen(InitialPositionSfen::EMPTY).unwrap();
        for kind in PIECE_TYPES_IN_DROP_ORDER {
            let mut record = Record::new(empty.clone());
            let mut cursor = RecordCursor::new(&record);
            let dropped = empty
                .create_move(MoveFrom::Drop(kind), Square::new(5, 5))
                .unwrap();
            record.append(&mut cursor, dropped, FORCED).unwrap();
            let (usen, _) = cursor.usen(&record).unwrap();
            let (read, _) = import_usen(&usen, 0, 0).unwrap();
            let read_move = read.record.first().next().unwrap().recorded_move().clone();
            assert_eq!(read_move, MoveOrSpecialMove::Move(dropped), "{kind:?}");
        }
    }

    #[test]
    fn the_current_move_is_the_node_at_the_ply_in_the_section() {
        let usen = "~0.7ku2jm6y2.~1.36e6y2.";
        let (read, cursor) = import_usen(usen, 1, 3).unwrap();
        let record = &read.record;
        assert_eq!(usis(record, &cursor), ["7g7f", "8c8d", "2g2f"]);
        // 欄の番号か手数が当たらなければ、開始局面にいる。分岐の選択は最後に足した分岐。
        let (read, cursor) = import_usen(usen, 2, 3).unwrap();
        assert_eq!(usis(&read.record, &cursor), Vec::<String>::new());
        let mut cursor = cursor;
        cursor.goto(&read.record, 3);
        assert_eq!(usis(&read.record, &cursor), ["7g7f", "8c8d", "2g2f"]);
    }

    #[test]
    fn the_ply_section_is_read_like_parse_int() {
        // 前の空白、符号、`0x` の 16 進、後ろの読まない字。負の手数は開始局面へ、大きな手数は末端へ。
        for (usen, ply) in [
            ("~0.7ku2jm.~ 1.36e.", 2),
            ("~0.7ku2jm.~-5.36e.", 1),
            ("~0.7ku2jm.~0x1.36e.", 2),
            ("~0.7ku2jm.~1a.36e.", 2),
            ("~0.7ku2jm.~99999999999999999999999999.36e.", 3),
        ] {
            let (read, _) = import_usen(usen, 0, 0).unwrap();
            let last = read.record.iter().last().unwrap();
            assert_eq!(last.ply(), ply, "{usen}");
        }
        assert_eq!(
            import_usen("~a.7ku.", 0, 0).unwrap_err(),
            InvalidUsenError::InvalidPly
        );
    }

    // DIFF-026: tsshogi は `.` の無い欄で、TypeError を投げる。
    #[test]
    fn a_section_without_a_dot_is_an_error() {
        assert_eq!(
            import_usen("~0", 0, 0).unwrap_err(),
            InvalidUsenError::MissingMoves
        );
        assert_eq!(
            import_usen("~0.7ku.~1", 0, 0).unwrap_err(),
            InvalidUsenError::MissingMoves
        );
    }

    // DIFF-027: tsshogi は、移動元の番号が升にも持ち駒の表にも当たらない手（`a4i` は 81、`a90` は 82、`c4i` は 97、`zzz` は
    // 287、`!!!` は NaN）から、駒の種類が `undefined` の手を作って足すか、表記を作るときに TypeError を投げる。
    #[test]
    fn a_from_number_outside_the_board_and_the_hand_table_is_an_invalid_move() {
        for usen in ["~0.a4i.", "~0.a90.", "~0.c4i.", "~0.zzz.", "~0.!!!."] {
            assert_eq!(
                import_usen(usen, 0, 0).unwrap_err(),
                InvalidUsenError::InvalidMove,
                "{usen}"
            );
        }
    }

    // DIFF-028: tsshogi は今の手へ進む手を確認して指し、持ち駒に無い飛車を打つ５五飛打を指せずに返らなくなる。
    #[test]
    fn the_current_move_is_reached_past_a_move_that_fails_validation() {
        let (read, cursor) = import_usen("~0.c28832.~1.2jm6y2.~0.6y2.", 0, 1).unwrap();
        assert_eq!(usis(&read.record, &cursor), ["R*5e"]);
        let (read, cursor) = import_usen("~0.c28832.~1.2jm6y2.~0.6y2.", 1, 3).unwrap();
        assert_eq!(usis(&read.record, &cursor), ["R*5e", "3c3d", "2g2f"]);
    }

    #[test]
    fn moves_are_cut_every_three_utf_16_units() {
        // 😀 は UTF-16 の2単位。`2😀` が1つの手（`2` の後ろを捨てる）、続く `2jm` が次の手になる。
        let (read, cursor) = import_usen("~0.7ku2\u{1f600}2jm.", 0, 3).unwrap();
        assert_eq!(usis(&read.record, &cursor), ["7g7f", "1a2a", "3c3d"]);
        assert_eq!(read.skipped_lines.len(), 1);
    }

    // DIFF-007: tsshogi は盤の外の升（`-7k` は筋 0・段 -6）へ動かした桂を配列の外に持ち続け、次の手でそれを取って持ち駒にする。
    #[test]
    fn a_piece_moved_to_a_square_outside_the_board_is_not_kept() {
        let (read, cursor) = import_usen("~0.-7k-32.", 0, 2).unwrap();
        assert_eq!(read.record.iter().count(), 3);
        assert_eq!(
            cursor.sfen(),
            "2sgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 3"
        );
    }

    #[test]
    fn letters_and_parts_not_read_are_reported_as_skipped() {
        for usen in [
            "~0.7ku.x",
            "~0.7ku.r.extra",
            "~0.7k!.",
            "~1a.7ku.",
            "~0x.7ku.",
            "~0.7ku.\n~0.7ku.R",
        ] {
            let (read, _) = import_usen(usen, 0, 0).unwrap();
            let last_line = usen.lines().count();
            let skipped: Vec<usize> = read
                .skipped_lines
                .iter()
                .map(|skipped| skipped.line_number)
                .collect();
            assert_eq!(skipped, [last_line], "{usen}");
        }
        for usen in ["~0.7ku.r", "~ 0. 7k.", "~0.."] {
            let (read, _) = import_usen(usen, 0, 0).unwrap();
            assert!(read.skipped_lines.is_empty(), "{usen}");
        }
    }

    #[test]
    fn a_usen_with_too_few_sections_or_a_bad_position_is_an_error() {
        assert_eq!(
            import_usen("", 0, 0).unwrap_err(),
            InvalidUsenError::TooFewSections
        );
        assert_eq!(
            import_usen("x~0.", 0, 0).unwrap_err(),
            InvalidUsenError::InvalidSfen
        );
    }

    #[test]
    fn a_cursor_on_a_node_the_record_does_not_have_writes_nothing() {
        let record = Record::default();
        let cursor = RecordCursor::new(&Record::default());
        assert_eq!(cursor.usen(&record), None);
    }
}
