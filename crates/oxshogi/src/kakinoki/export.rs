//! KIF、KI2、BOD の書き出し。

use std::collections::HashMap;

use super::{format_kif_move, handicap_name, metadata_key_to_kakinoki, FormatKifMoveOptions};
use crate::color::Color;
use crate::hand::Hand;
use crate::helpers::string::ReturnCode;
use crate::helpers::time::{push_milliseconds_as_hhmmss, push_milliseconds_as_mss};
use crate::moves::{Move, MoveOrSpecialMove, SpecialMove, SpecialMoveType};
use crate::position::{DoMoveOption, Position};
use crate::record::{ElapsedTotals, Node, NodeId, Record, RecordMetadata};
use crate::square::Square;
use crate::text::{
    format_move, number_to_kanji, piece_type_to_string_for_board, rank_to_kanji, FormatMoveOptions,
};

/// [`export_kif`] の書式。
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(default, rename_all = "camelCase")
)]
pub struct KifExportOptions {
    /// 改行の文字。既定は LF。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub return_code: ReturnCode,
    /// 先頭に `#` の行として書くコメント。空なら書かない。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub comment: String,
}

/// [`export_ki2`] の書式。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(default, rename_all = "camelCase")
)]
pub struct Ki2ExportOptions {
    /// 改行の文字。既定は LF。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub return_code: ReturnCode,
}

/// 棋譜を KIF にする。
///
/// 全部の分岐、コメント、しおりを書く。次の情報は失われる。
///
/// - 消費時間の1秒未満の部分（R-KIF-008）
/// - 利用者のデータ
/// - 最大手数と引き分けの区別。KIF に対応する語がないため、どちらも `持将棋` と書く
pub fn export_kif(record: &Record, options: &KifExportOptions) -> String {
    let return_code = options.return_code.as_str();
    let mut text = String::new();
    if !options.comment.is_empty() {
        for line in options.comment.split('\n') {
            text.push('#');
            text.push_str(line);
            text.push_str(return_code);
        }
    }
    push_metadata(&mut text, record.metadata(), return_code);
    push_initial_position(&mut text, record.initial_position(), return_code);
    text.push_str("手数----指手---------消費時間--");
    text.push_str(return_code);
    let mut totals = ElapsedTotals::new(record);
    for node in record.iter() {
        if node.ply() != 0 {
            if !node.is_first_branch() {
                text.push_str(return_code);
                text.push_str(&format!("変化：{}手", node.ply()));
                text.push_str(return_code);
            }
            text.push_str(&format!("{:>4} ", node.ply()));
            match node.recorded_move() {
                MoveOrSpecialMove::Move(played) => {
                    let prev = node.prev().and_then(|prev| move_of(&prev));
                    text.push_str(&format_kif_move(
                        *played,
                        FormatKifMoveOptions {
                            prev,
                            padding: true,
                        },
                    ));
                }
                MoveOrSpecialMove::Special(special) => {
                    let word = special_move_word(special);
                    text.push_str(word);
                    // 1文字を半角2つ分の幅とみなす。
                    let width = word.encode_utf16().count().saturating_mul(2);
                    text.push_str(&" ".repeat(12usize.saturating_sub(width)));
                }
            }
            text.push_str(" (");
            push_milliseconds_as_mss(&mut text, node.elapsed_ms());
            text.push('/');
            push_milliseconds_as_hhmmss(&mut text, totals.total_elapsed_ms(node));
            text.push(')');
            // Kifu for Windows と同じく、後ろに分岐がある手の行末に `+` を付ける。
            if node.branch().is_some() {
                text.push('+');
            }
            text.push_str(return_code);
        }
        push_comment(&mut text, node.comment(), return_code);
        if !node.bookmark().is_empty() {
            text.push('&');
            text.push_str(node.bookmark());
            text.push_str(return_code);
        }
    }
    text
}

/// 棋譜を KI2 にする。
///
/// 全部の分岐、コメント、しおりを書き、消費時間と利用者のデータは書かない。
/// 最大手数と引き分けは、どちらも `持将棋` と書く。
pub fn export_ki2(record: &Record, options: &Ki2ExportOptions) -> String {
    let return_code = options.return_code.as_str();
    let mut text = String::new();
    let mut moves_in_line = 0usize;
    let mut last_move_width = 0usize;
    push_metadata(&mut text, record.metadata(), return_code);
    push_initial_position(&mut text, record.initial_position(), return_code);
    let mut positions: HashMap<NodeId, Position> = HashMap::new();
    for node in record.iter() {
        let position_before = node
            .prev()
            .and_then(|prev| positions.get(&prev.id()))
            .cloned()
            .unwrap_or_else(|| record.initial_position().clone());
        if let Some(prev) = node.prev() {
            if !node.is_first_branch() {
                if !text.ends_with(return_code) {
                    text.push_str(return_code);
                }
                text.push_str(return_code);
                text.push_str(&format!("変化：{}手", node.ply()));
                text.push_str(return_code);
            }
            match node.recorded_move() {
                MoveOrSpecialMove::Move(played) => {
                    let written = format_move(
                        &position_before,
                        *played,
                        FormatMoveOptions {
                            last_move: move_of(&prev),
                            compatible: true,
                        },
                    );
                    if text.ends_with(return_code) {
                        moves_in_line = 0;
                    } else {
                        text.push_str(&" ".repeat(12usize.saturating_sub(last_move_width * 2)));
                    }
                    text.push_str(&written);
                    last_move_width = written.encode_utf16().count();
                    moves_in_line += 1;
                    if moves_in_line >= 6 {
                        text.push_str(return_code);
                    }
                }
                MoveOrSpecialMove::Special(special) => {
                    if !text.ends_with(return_code) {
                        text.push_str(return_code);
                    }
                    text.push_str(&format!("まで{}手で", node.ply().saturating_sub(1)));
                    text.push_str(&end_of_game_phrase(special, node.next_color()));
                    text.push_str(return_code);
                }
            }
        }
        if !node.comment().is_empty() {
            if !text.ends_with(return_code) {
                text.push_str(return_code);
            }
            push_comment(&mut text, node.comment(), return_code);
        }
        if !node.bookmark().is_empty() {
            if !text.ends_with(return_code) {
                text.push_str(return_code);
            }
            text.push('&');
            text.push_str(node.bookmark());
            text.push_str(return_code);
        }
        let mut position = position_before;
        if let MoveOrSpecialMove::Move(played) = node.recorded_move() {
            position.do_move(*played, REPLAY);
        }
        positions.insert(node.id(), position);
    }
    text
}

/// `node` の局面を BOD にする。最後の行に、手数と直前の指し手を書く。
pub fn export_bod(node: Node<'_>, return_code: ReturnCode) -> String {
    let return_code = return_code.as_str();
    let mut text = String::new();
    push_bod(&mut text, &node.position(), return_code);
    let last_move = move_of(&node).map_or_else(String::new, |played| {
        format_kif_move(played, FormatKifMoveOptions::default())
    });
    text.push_str(&format!("手数＝{}  {last_move}  まで", node.ply()));
    text.push_str(return_code);
    text
}

/// R-RULE-002: 記録された指し手は、合法手かどうかを検査せずに指す。
const REPLAY: DoMoveOption = DoMoveOption {
    ignore_validation: true,
};

fn move_of(node: &Node<'_>) -> Option<Move> {
    match node.recorded_move() {
        MoveOrSpecialMove::Move(played) => Some(*played),
        MoveOrSpecialMove::Special(_) => None,
    }
}

fn push_metadata(text: &mut String, metadata: &RecordMetadata, return_code: &str) {
    for key in metadata.standard_metadata_keys() {
        text.push_str(metadata_key_to_kakinoki(key));
        text.push('：');
        text.push_str(metadata.standard_metadata(key).unwrap_or_default());
        text.push_str(return_code);
    }
    for key in metadata.custom_metadata_keys() {
        text.push_str(key);
        text.push('：');
        text.push_str(metadata.custom_metadata(key).unwrap_or_default());
        text.push_str(return_code);
    }
}

/// 開始局面を、手合割の名前（R-HC-003）で書く。対応する名前がなければ BOD で書く（R-HC-005）。
fn push_initial_position(text: &mut String, position: &Position, return_code: &str) {
    let Some(name) = handicap_name(&position.sfen()) else {
        return push_bod(text, position, return_code);
    };
    text.push_str("手合割：");
    text.push_str(name);
    text.push_str(return_code);
}

/// 盤面、持ち駒、手番を BOD で書く（R-KIF-014）。
fn push_bod(text: &mut String, position: &Position, return_code: &str) {
    text.push_str("後手の持駒：");
    push_hand(text, position.white_hand());
    text.push_str(return_code);
    text.push_str("  ９ ８ ７ ６ ５ ４ ３ ２ １");
    text.push_str(return_code);
    text.push_str("+---------------------------+");
    text.push_str(return_code);
    for rank in 1..=9 {
        text.push('|');
        for file in (1..=9).rev() {
            match position.board().at(Square::new(file, rank)) {
                None => text.push_str(" ・"),
                Some(piece) => {
                    text.push(match piece.color() {
                        Color::Black => ' ',
                        Color::White => 'v',
                    });
                    text.push_str(piece_type_to_string_for_board(piece.kind()));
                }
            }
        }
        text.push('|');
        text.push_str(rank_to_kanji(rank).unwrap_or_default());
        text.push_str(return_code);
    }
    text.push_str("+---------------------------+");
    text.push_str(return_code);
    text.push_str("先手の持駒：");
    push_hand(text, position.black_hand());
    text.push_str(return_code);
    text.push_str(match position.color() {
        Color::Black => "先手番",
        Color::White => "後手番",
    });
    text.push_str(return_code);
}

fn push_hand(text: &mut String, hand: &Hand) {
    let start = text.len();
    for (kind, count) in hand.iter() {
        if count >= 1 {
            text.push_str(piece_type_to_string_for_board(kind));
            if count >= 2 {
                text.push_str(number_to_kanji(count).unwrap_or("undefined"));
            }
            text.push('\u{3000}');
        }
    }
    if text.len() == start {
        text.push_str("なし");
    }
}

fn push_comment(text: &mut String, comment: &str, return_code: &str) {
    if comment.is_empty() {
        return;
    }
    let comment = comment.strip_suffix('\n').unwrap_or(comment);
    text.push('*');
    text.push_str(&comment.replace('\n', &format!("{return_code}*")));
    text.push_str(return_code);
}

fn special_move_word(special: &SpecialMove) -> &str {
    use SpecialMoveType as Type;
    let kind = match special {
        SpecialMove::Predefined(predefined) => predefined.kind(),
        SpecialMove::Any(any) => return any.name(),
    };
    match kind {
        Type::Start => "",
        Type::Resign => "投了",
        Type::Interrupt => "中断",
        // R-KIF-007 に、最大手数と引き分けの語はない。
        Type::MaxMoves | Type::Impass | Type::Draw => "持将棋",
        Type::RepetitionDraw => "千日手",
        Type::Mate => "詰み",
        Type::NoMate => "不詰",
        Type::Timeout => "切れ負け",
        Type::FoulWin => "反則勝ち",
        Type::FoulLose => "反則負け",
        Type::EnteringOfKing => "入玉勝ち",
        Type::WinByDefault => "不戦勝",
        Type::LoseByDefault => "不戦敗",
        Type::Try => "トライ",
    }
}

/// KI2 の `まで<N>手で` の後に書く語句を返す。
fn end_of_game_phrase(special: &SpecialMove, next_color: Color) -> String {
    let SpecialMove::Predefined(predefined) = special else {
        return special_move_word(special).to_owned();
    };
    let (next, last) = match next_color {
        Color::Black => ("先手", "後手"),
        Color::White => ("後手", "先手"),
    };
    match predefined.kind() {
        SpecialMoveType::Resign => format!("{last}の勝ち"),
        SpecialMoveType::Timeout => format!("時間切れにより{last}の勝ち"),
        SpecialMoveType::EnteringOfKing => format!("{next}の入玉勝ち"),
        SpecialMoveType::FoulWin => format!("{next}の反則勝ち"),
        SpecialMoveType::FoulLose => format!("{next}の反則負け"),
        _ => special_move_word(special).to_owned(),
    }
}
