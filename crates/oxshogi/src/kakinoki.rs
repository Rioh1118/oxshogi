//! 柿木形式（KIF・KI2）。いまあるのは、見出しの語と標準のキーの対応と、KIF の指し手の書き方だけ。

use crate::moves::{Move, MoveFrom};
use crate::record::RecordMetadataKey;
use crate::text::{piece_type_to_string_for_move, push_square};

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

#[cfg(test)]
mod tests {
    use super::*;

    // DIFF-003: tsshogi は語の表を普通のオブジェクトで引くので、これらの語には `Object.prototype` の関数を返す。
    // 見出しのキーではないので、Rust は `None` を返す。
    #[test]
    fn names_of_object_prototype_are_not_metadata_keys() {
        for name in ["toString", "__proto__", "constructor", "hasOwnProperty"] {
            assert_eq!(kakinoki_to_metadata_key(name), None, "{name}");
        }
    }
}
