//! KIF・KI2・局面図（BOD）の書き手。

use std::collections::HashMap;

use super::{format_kif_move, metadata_key_to_kakinoki, FormatKifMoveOptions};
use crate::color::Color;
use crate::hand::Hand;
use crate::helpers::string::ReturnCode;
use crate::helpers::time::{push_milliseconds_as_hhmmss, push_milliseconds_as_mss};
use crate::moves::{Move, MoveOrSpecialMove, SpecialMove, SpecialMoveType};
use crate::position::{DoMoveOption, InitialPositionSfen, Position};
use crate::record::{ElapsedTotals, Node, NodeId, Record, RecordMetadata};
use crate::square::Square;
use crate::text::{
    format_move, number_to_kanji, piece_type_to_string_for_board, rank_to_kanji, FormatMoveOptions,
};

/// [`export_kif`] の書き方の指定。既定は、改行が LF で、先頭のコメントが無い。
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(default, rename_all = "camelCase")
)]
pub struct KifExportOptions {
    /// 行の終わりに書く改行。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub return_code: ReturnCode,
    /// 棋譜の前に `#` の行で書くコメント。`\n` で行に分ける。空なら書かない。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub comment: String,
}

/// [`export_ki2`] の書き方の指定。既定は、改行が LF。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(default, rename_all = "camelCase")
)]
pub struct Ki2ExportOptions {
    /// 行の終わりに書く改行。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub return_code: ReturnCode,
}

/// 棋譜 `record` を KIF の文字列にする。
///
/// 見出し、開始局面（手合割の名前か局面図）、`手数----指手--` の行、指し手の順に、全部の分岐を書く。指し手は1行に1手で、
/// 手数・指し手（[`format_kif_move`]）・消費時間を書き、後ろに分岐がある手は行の末尾に `+` を付ける。分岐は
/// `変化：N手` の行から書く。コメントは `*` の行、しおりは `&` の行。
///
/// 書けないもの: 秒より細かい消費時間（R-KIF-008）、利用者のデータ。終局の語は R-KIF-007 の語で書き、語の無い最大手数・
/// 引き分けは `持将棋`、トライは `トライ` と書く。名前だけの特殊な指し手は、その名前で書く。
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
                    // JS の文字列の長さと同じく UTF-16 の単位で数え、1単位を半角2つ分の幅とする。
                    let width = word.encode_utf16().count().saturating_mul(2);
                    text.push_str(&" ".repeat(12usize.saturating_sub(width)));
                }
            }
            text.push_str(" (");
            push_milliseconds_as_mss(&mut text, node.elapsed_ms());
            text.push('/');
            push_milliseconds_as_hhmmss(&mut text, totals.total_elapsed_ms(node));
            text.push(')');
            // Kifu for Windows にならい、後ろに分岐がある手は行の末尾に `+` を付ける。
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

/// 棋譜 `record` を KI2 の文字列にする。
///
/// 見出しと開始局面は [`export_kif`] と同じ。指し手は [`format_move`] の表記（手番の記号は `▲`・`△`）で、1行に6手まで、
/// 手の幅を揃える空白で区切って並べる。終局は `まで<N>手で<句>` の行（投了は `<勝った側>の勝ち` など）。分岐は
/// `変化：N手` の行から書く。コメントとしおりは [`export_kif`] と同じ。
///
/// 書けないもの: 消費時間（KI2 に書く所が無い）、利用者のデータ。最大手数・引き分けは `持将棋` と書く。
pub fn export_ki2(record: &Record, options: &Ki2ExportOptions) -> String {
    let return_code = options.return_code.as_str();
    let mut text = String::new();
    let mut moves_in_line = 0usize;
    let mut last_move_width = 0usize;
    push_metadata(&mut text, record.metadata(), return_code);
    push_initial_position(&mut text, record.initial_position(), return_code);
    // ノードの局面。木は親を子より先に返すので、親の局面に手を指して子の局面にする。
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

/// ノード `node` の局面を、局面図（BOD）の文字列にする。
///
/// 局面図（後手の持ち駒、盤、先手の持ち駒、手番の行）の後に、`手数＝<手数>  <直前の指し手>  まで` の行を書く。直前の
/// 指し手は KIF の指し手の書き方（[`format_kif_move`]）で、ノードの手が特殊な指し手なら空。
///
/// 木は今の手を持たないので、書くノードを渡す（[`Record::find_node`]）。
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

/// 記録された手は、確認せずに指す（R-RULE-002: 反則手が記録された棋譜も正常な入力）。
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

/// 開始局面。平手と駒落ち10種（[`InitialPositionSfen`] に定数のある手合割）は手合割の名前で書き、ほか（三枚落ち・
/// 五枚落ちなどの手合割5種を含む）は局面図で書く。
fn push_initial_position(text: &mut String, position: &Position, return_code: &str) {
    let name = match position.sfen().as_str() {
        InitialPositionSfen::STANDARD => "平手",
        InitialPositionSfen::HANDICAP_LANCE => "香落ち",
        InitialPositionSfen::HANDICAP_RIGHT_LANCE => "右香落ち",
        InitialPositionSfen::HANDICAP_BISHOP => "角落ち",
        InitialPositionSfen::HANDICAP_ROOK => "飛車落ち",
        InitialPositionSfen::HANDICAP_ROOK_LANCE => "飛香落ち",
        InitialPositionSfen::HANDICAP_2PIECES => "二枚落ち",
        InitialPositionSfen::HANDICAP_4PIECES => "四枚落ち",
        InitialPositionSfen::HANDICAP_6PIECES => "六枚落ち",
        InitialPositionSfen::HANDICAP_8PIECES => "八枚落ち",
        InitialPositionSfen::HANDICAP_10PIECES => "十枚落ち",
        _ => return push_bod(text, position, return_code),
    };
    text.push_str("手合割：");
    text.push_str(name);
    text.push_str(return_code);
}

/// 局面図（R-KIF-014）。後手の持ち駒、筋の数字と枠、9 段の盤、枠、先手の持ち駒、手番の行。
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

/// 持ち駒の行の中身。歩・香・桂・銀・金・角・飛の順に、駒と、2枚からは漢数字の枚数を書き、全角の空白で区切る。
/// 1枚も無ければ `なし`。19 枚からは、漢数字にできないので枚数を `undefined` と書く。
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

/// コメントを `*` の行にする。末尾の改行は1つだけ除き、コメントの中の改行ごとに行を分ける。
fn push_comment(text: &mut String, comment: &str, return_code: &str) {
    if comment.is_empty() {
        return;
    }
    let comment = comment.strip_suffix('\n').unwrap_or(comment);
    text.push('*');
    text.push_str(&comment.replace('\n', &format!("{return_code}*")));
    text.push_str(return_code);
}

/// KIF の指し手の行の終局の語。名前だけの特殊な指し手はその名前。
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
        // R-KIF-007 に語が無く、持将棋と書く。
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

/// KI2 の `まで<N>手で` の後ろの句。`next_color` は特殊な指し手のノードで次に指す側。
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
