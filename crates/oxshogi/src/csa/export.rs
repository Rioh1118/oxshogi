//! CSA の書き手。tsshogi 2.3.4 の `exportCSA`・`formatCSAMove` と同じ文字列を書く。違える所は
//! `docs/tsshogi-differences.md` の DIFF-021。

use super::csa_special_move_name;
use crate::color::Color;
use crate::hand::Hand;
use crate::helpers::string::ReturnCode;
use crate::helpers::time::js_number_string;
use crate::moves::{Move, MoveFrom, MoveOrSpecialMove};
use crate::piece::{promoted_piece_type, PieceType};
use crate::position::{InitialPositionSfen, Position};
use crate::record::RecordMetadataKey as Key;
use crate::record::{black_player_name, white_player_name, Record, RecordMetadata};
use crate::square::Square;

/// CSA V3.0 の文字コードの宣言（`'CSA encoding=`）に書く名前。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify)
)]
pub enum CsaV3Encoding {
    /// `UTF-8`。
    #[default]
    #[cfg_attr(feature = "tsify", serde(rename = "UTF-8"))]
    Utf8,
    /// `SHIFT_JIS`。
    #[cfg_attr(feature = "tsify", serde(rename = "SHIFT_JIS"))]
    ShiftJis,
}

impl CsaV3Encoding {
    /// 宣言に書く名前。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::ShiftJis => "SHIFT_JIS",
        }
    }
}

/// [`CsaExportOptions::v3`] の書き方の指定。既定は、文字コードの宣言が `UTF-8` で、消費時間を秒で書く。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(default, rename_all = "camelCase")
)]
pub struct CsaV3Options {
    /// 1行目の文字コードの宣言に書く名前。書き手は文字列を返すだけで、文字コードを変えない。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub encoding: CsaV3Encoding,
    /// 真なら、秒より細かい消費時間を `T1.5` のように小数で書く。偽なら秒に切り捨てる。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub milliseconds: bool,
}

/// [`export_csa`] の書き方の指定。既定は、改行が LF で、V2.2 で書き、先頭のコメントが無い。
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(default, rename_all = "camelCase")
)]
pub struct CsaExportOptions {
    /// 行の終わりに書く改行。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub return_code: ReturnCode,
    /// `Some` なら V3.0 で書く。`None` なら V2.2。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub v3: Option<CsaV3Options>,
    /// 版の行の前に `'` の行で書くコメント。`\n` で行に分ける。空なら書かない。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub comment: String,
}

/// 指し手 `played` を CSA の指し手の文（`+7776FU`）にする。
///
/// 先後の記号、移動元（打つ手は `00`）、移動先、移動した後の駒の名前（R-CSA-007）の順に繋ぐ。盤の外の升は、筋と段の
/// 数をそのまま並べる（tsshogi と同じ）。
pub fn format_csa_move(played: Move) -> String {
    let mut text = String::from(match played.color() {
        Color::Black => "+",
        Color::White => "-",
    });
    match played.from() {
        MoveFrom::Square(from) => push_square(&mut text, from),
        MoveFrom::Drop(_) => text.push_str("00"),
    }
    push_square(&mut text, played.to());
    let kind = if played.promote() {
        promoted_piece_type(played.piece_type())
    } else {
        played.piece_type()
    };
    text.push_str(csa_piece_name(kind));
    text
}

/// 棋譜 `record` を CSA の文字列にする。
///
/// V3.0 なら文字コードの宣言の行、先頭のコメント、版の行、見出し（`N+`・`N-`・`$` の行）、開始局面（平手と駒落ち10種は
/// `PI` の行、ほかは `P1`〜`P9`・`P+`・`P-`）と手番の行、本譜の指し手と消費時間（`T` の行）の順に書く。コメントは
/// `'*` の行。
///
/// 書けないもの: 分岐（本譜だけを書く）、しおり、利用者のデータ、`$` のキーの無い見出しと自由な見出し（R-CSA-004）、
/// CSA の語の無い特殊な指し手（不戦勝・不戦敗・トライ・名前だけの特殊な指し手。その手の行も `T` の行も書かない）。
/// 下手・上手の名前は `N+`・`N-` に書く。棋戦が無ければ、表題・作品名・発表誌を `$EVENT` に書く。V3.0 で
/// `milliseconds` が偽なら、秒より細かい消費時間。
pub fn export_csa(record: &Record, options: &CsaExportOptions) -> String {
    let return_code = options.return_code.as_str();
    let mut text = String::new();
    if let Some(v3) = options.v3 {
        text.push_str("'CSA encoding=");
        text.push_str(v3.encoding.as_str());
        text.push_str(return_code);
    }
    if !options.comment.is_empty() {
        for line in options.comment.split('\n') {
            text.push('\'');
            text.push_str(line);
            text.push_str(return_code);
        }
    }
    text.push_str(if options.v3.is_some() { "V3.0" } else { "V2.2" });
    text.push_str(return_code);
    push_metadata(&mut text, record.metadata(), return_code);
    push_initial_position(&mut text, record.initial_position(), return_code);
    let milliseconds = options.v3.is_some_and(|v3| v3.milliseconds);
    let mut node = Some(record.first());
    while let Some(current) = node {
        if current.ply() != 0 {
            let statement = match current.recorded_move() {
                MoveOrSpecialMove::Move(played) => Some(format_csa_move(*played)),
                MoveOrSpecialMove::Special(special) => {
                    csa_special_move_name(special, current.next_color())
                        .map(|name| format!("%{name}"))
                }
            };
            if let Some(statement) = statement {
                text.push_str(&statement);
                text.push_str(return_code);
                let elapsed_ms = current.elapsed_ms();
                let seconds = if milliseconds && elapsed_ms % 1e3 != 0.0 {
                    elapsed_ms / 1e3
                } else {
                    (elapsed_ms / 1e3).floor()
                };
                text.push('T');
                text.push_str(&js_number_string(seconds));
                text.push_str(return_code);
            }
        }
        let comment = current.comment();
        if !comment.is_empty() {
            let comment = comment.strip_suffix('\n').unwrap_or(comment);
            for line in comment.split('\n') {
                text.push_str("'*");
                text.push_str(line);
                text.push_str(return_code);
            }
        }
        node = current.next();
    }
    text
}

/// 移動元か移動先の升。筋と段の数を続けて書く。
fn push_square(text: &mut String, square: Square) {
    text.push_str(&square.file().to_string());
    text.push_str(&square.rank().to_string());
}

/// CSA の駒の名前（R-CSA-005）。
fn csa_piece_name(kind: PieceType) -> &'static str {
    match kind {
        PieceType::King => "OU",
        PieceType::Rook => "HI",
        PieceType::Dragon => "RY",
        PieceType::Bishop => "KA",
        PieceType::Horse => "UM",
        PieceType::Gold => "KI",
        PieceType::Silver => "GI",
        PieceType::PromSilver => "NG",
        PieceType::Knight => "KE",
        PieceType::PromKnight => "NK",
        PieceType::Lance => "KY",
        PieceType::PromLance => "NY",
        PieceType::Pawn => "FU",
        PieceType::PromPawn => "TO",
    }
}

fn push_metadata(text: &mut String, metadata: &RecordMetadata, return_code: &str) {
    let mut push = |prefix: &str, value: &str| {
        text.push_str(prefix);
        text.push_str(value);
        text.push_str(return_code);
    };
    let standard = |key| metadata.standard_metadata(key);
    if let Some(name) = black_player_name(metadata) {
        push("N+", name);
    }
    if let Some(name) = white_player_name(metadata) {
        push("N-", name);
    }
    let event = standard(Key::Tournament)
        .or_else(|| standard(Key::Title))
        .or_else(|| standard(Key::OpusName))
        .or_else(|| standard(Key::PublishedBy));
    if let Some(event) = event {
        push("$EVENT:", event);
    }
    if let Some(site) = standard(Key::Place) {
        push("$SITE:", site);
    }
    // DIFF-021: tsshogi は開始日時の先頭の 10 字（日付）を落とし、`$END_TIME` に対局日の 11 字目からを書く。
    if let Some(start) = standard(Key::StartDatetime).or_else(|| standard(Key::Date)) {
        push("$START_TIME:", start);
    }
    if let Some(end) = standard(Key::EndDatetime) {
        push("$END_TIME:", end);
    }
    if let Some(opening) = standard(Key::Strategy) {
        push("$OPENING:", opening);
    }
    if let Some(time_limit) = standard(Key::TimeLimit) {
        if is_v2_time_limit(time_limit) {
            push("$TIME_LIMIT:", time_limit);
        } else if is_v3_time_limit(time_limit) {
            push("$TIME:", time_limit);
        }
    }
    if let Some(time_limit) = standard(Key::BlackTimeLimit).filter(|v| is_v3_time_limit(v)) {
        push("$TIME+:", time_limit);
    }
    if let Some(time_limit) = standard(Key::WhiteTimeLimit).filter(|v| is_v3_time_limit(v)) {
        push("$TIME-:", time_limit);
    }
    if let Some(max_moves) = standard(Key::MaxMoves) {
        push("$MAX_MOVES:", max_moves);
    }
    if let Some(jishogi) = standard(Key::Jishogi) {
        push("$JISHOGI:", jishogi);
    }
    if let Some(note) = standard(Key::Note) {
        push("$NOTE:", note);
    }
}

/// `^[0-9]+:[0-9]{2}\+[0-9]+$`（V2.2 の `$TIME_LIMIT` の形 `時:分+秒`）。
fn is_v2_time_limit(value: &str) -> bool {
    let is_digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    value
        .split_once(':')
        .and_then(|(hours, rest)| Some((hours, rest.split_once('+')?)))
        .is_some_and(|(hours, (minutes, seconds))| {
            is_digits(hours) && minutes.len() == 2 && is_digits(minutes) && is_digits(seconds)
        })
}

/// `^[0-9.]+\+[0-9.]+\+[0-9.]+$`（V3.0 の `$TIME` の形 `持ち時間+秒読み+加算`）。
fn is_v3_time_limit(value: &str) -> bool {
    let parts: Vec<&str> = value.split('+').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
}

/// 開始局面。平手と駒落ち10種は `PI` に落とす駒を続けた行、ほかは盤面の段と持ち駒の行。どちらも手番の行で終える。
fn push_initial_position(text: &mut String, position: &Position, return_code: &str) {
    let handicap = match position.sfen().as_str() {
        InitialPositionSfen::STANDARD => Some(("PI", "+")),
        InitialPositionSfen::HANDICAP_LANCE => Some(("PI11KY", "-")),
        InitialPositionSfen::HANDICAP_RIGHT_LANCE => Some(("PI91KY", "-")),
        InitialPositionSfen::HANDICAP_BISHOP => Some(("PI22KA", "-")),
        InitialPositionSfen::HANDICAP_ROOK => Some(("PI82HI", "-")),
        InitialPositionSfen::HANDICAP_ROOK_LANCE => Some(("PI82HI11KY", "-")),
        InitialPositionSfen::HANDICAP_2PIECES => Some(("PI82HI22KA", "-")),
        InitialPositionSfen::HANDICAP_4PIECES => Some(("PI82HI22KA11KY91KY", "-")),
        InitialPositionSfen::HANDICAP_6PIECES => Some(("PI82HI22KA21KE81KE11KY91KY", "-")),
        InitialPositionSfen::HANDICAP_8PIECES => Some(("PI82HI22KA31GI71GI21KE81KE11KY91KY", "-")),
        InitialPositionSfen::HANDICAP_10PIECES => {
            Some(("PI82HI22KA41KI61KI31GI71GI21KE81KE11KY91KY", "-"))
        }
        _ => None,
    };
    if let Some((pi, turn)) = handicap {
        text.push_str(pi);
        text.push_str(return_code);
        text.push_str(turn);
        text.push_str(return_code);
        return;
    }
    for rank in 1..=9 {
        text.push('P');
        text.push_str(&rank.to_string());
        for file in (1..=9).rev() {
            match position.board().at(Square::new(file, rank)) {
                None => text.push_str(" * "),
                Some(piece) => {
                    text.push(match piece.color() {
                        Color::Black => '+',
                        Color::White => '-',
                    });
                    text.push_str(csa_piece_name(piece.kind()));
                }
            }
        }
        text.push_str(return_code);
    }
    text.push_str("P+");
    push_hand(text, position.black_hand());
    text.push_str(return_code);
    text.push_str("P-");
    push_hand(text, position.white_hand());
    text.push_str(return_code);
    text.push_str(match position.color() {
        Color::Black => "+",
        Color::White => "-",
    });
    text.push_str(return_code);
}

/// 持ち駒を、歩・香・桂・銀・金・角・飛の順に1枚ずつ `00FU` と並べる。
fn push_hand(text: &mut String, hand: &Hand) {
    for (kind, count) in hand.iter() {
        for _ in 0..count {
            text.push_str("00");
            text.push_str(csa_piece_name(kind));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::RecordMetadataKey;

    fn written_header(metadata: &[(RecordMetadataKey, &str)]) -> Vec<String> {
        let mut record = Record::new(Position::new());
        let mut held = RecordMetadata::new();
        for (key, value) in metadata {
            held.set_standard_metadata(*key, *value);
        }
        record.set_metadata(held);
        export_csa(&record, &CsaExportOptions::default())
            .lines()
            .filter(|line| line.starts_with("$START_TIME") || line.starts_with("$END_TIME"))
            .map(str::to_owned)
            .collect()
    }

    // DIFF-021: tsshogi は `$START_TIME` に開始日時の 11 字目から（時刻だけ）を書き、`$END_TIME` に終了日時ではなく
    // 対局日の 11 字目からを書く。Rust は開始日時と終了日時を、日付ごとそのまま書く。
    #[test]
    fn start_and_end_datetimes_are_written_with_their_dates() {
        let header = written_header(&[
            (RecordMetadataKey::StartDatetime, "2024/01/02 10:00:00"),
            (RecordMetadataKey::EndDatetime, "2024/01/02 18:30:00"),
            (RecordMetadataKey::Date, "2024/01/02 10:00:00"),
        ]);
        assert_eq!(
            header,
            vec![
                "$START_TIME:2024/01/02 10:00:00",
                "$END_TIME:2024/01/02 18:30:00"
            ]
        );
    }

    // DIFF-021: 開始日時が無ければ、tsshogi と同じく対局日を `$START_TIME` に書く。tsshogi は先頭の 10 字を落とすので、
    // 日付だけの対局日は `$START_TIME:` と空で書く。
    #[test]
    fn the_date_is_written_as_the_start_time_without_a_start_datetime() {
        let header = written_header(&[(RecordMetadataKey::Date, "2024/01/02")]);
        assert_eq!(header, vec!["$START_TIME:2024/01/02"]);
    }
}
