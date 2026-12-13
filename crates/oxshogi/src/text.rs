//! 表記。指し手を人が読む文字列にする書き方と、その文字列から指し手を読む読み方。
//!
//! 書くのは「同」・相対表記（`右`・`上` など）・成・不成・打と、特殊な指し手の語。読み筋（エンジンが読んだ手の並び）の
//! 書き方と読み方（[`format_pv`]・[`parse_pv`]・[`parse_usi_pv`]）も置く。

use crate::color::Color;
use crate::direction::{
    direction_to_h_direction, direction_to_v_direction, reverse_direction, HDirection, VDirection,
};
use crate::errors::InvalidMoveError;
use crate::helpers::string::is_js_space;
use crate::moves::{Move, MoveFrom, SpecialMove, SpecialMoveType};
use crate::piece::{is_promotable, Piece, PieceType, HAND_PIECE_TYPES};
use crate::position::{is_promotable_rank, DoMoveOption, Position};
use crate::square::Square;

/// 筋か段の数を書いた1字か2字（`7`・`７`・`七`・`十一` など）を数にする。表に無い文字列は `None`。
///
/// 読めるのは、半角と全角の 1〜9、漢数字の一〜十八。
pub fn string_to_number(s: &str) -> Option<i32> {
    let number = match s {
        "1" | "１" | "一" => 1,
        "2" | "２" | "二" => 2,
        "3" | "３" | "三" => 3,
        "4" | "４" | "四" => 4,
        "5" | "５" | "五" => 5,
        "6" | "６" | "六" => 6,
        "7" | "７" | "七" => 7,
        "8" | "８" | "八" => 8,
        "9" | "９" | "九" => 9,
        "十" => 10,
        "十一" => 11,
        "十二" => 12,
        "十三" => 13,
        "十四" => 14,
        "十五" => 15,
        "十六" => 16,
        "十七" => 17,
        "十八" => 18,
        _ => return None,
    };
    Some(number)
}

/// 指し手に書く駒の名前（`歩`・`成銀`・`全` など）を駒の種類にする。表に無い文字列は `None`。
///
/// 異体（`王`・`竜`・`全`・`圭`・`杏`）も読む（R-NOT-006）。
pub fn string_to_piece_type(piece: &str) -> Option<PieceType> {
    let kind = match piece {
        "王" | "玉" => PieceType::King,
        "飛" => PieceType::Rook,
        "龍" | "竜" => PieceType::Dragon,
        "角" => PieceType::Bishop,
        "馬" => PieceType::Horse,
        "金" => PieceType::Gold,
        "銀" => PieceType::Silver,
        "成銀" | "全" => PieceType::PromSilver,
        "桂" => PieceType::Knight,
        "成桂" | "圭" => PieceType::PromKnight,
        "香" => PieceType::Lance,
        "成香" | "杏" => PieceType::PromLance,
        "歩" => PieceType::Pawn,
        "と" => PieceType::PromPawn,
        _ => return None,
    };
    Some(kind)
}

const KANJI_NUMBERS: [&str; 18] = [
    "一", "二", "三", "四", "五", "六", "七", "八", "九", "十", "十一", "十二", "十三", "十四",
    "十五", "十六", "十七", "十八",
];
const FILE_CHARS: [&str; 9] = ["１", "２", "３", "４", "５", "６", "７", "８", "９"];

fn nth_of<const N: usize>(table: &[&'static str; N], n: i32) -> Option<&'static str> {
    let index = usize::try_from(n.checked_sub(1)?).ok()?;
    table.get(index).copied()
}

/// 1〜18 の数 `n` を漢数字（`一`〜`十八`）にする。ほかの数は `None`。
pub fn number_to_kanji(n: i32) -> Option<&'static str> {
    nth_of(&KANJI_NUMBERS, n)
}

/// 筋 `file`（1〜9）を全角の数字（`１`〜`９`）にする。盤の外の筋は `None`。
pub fn file_to_multi_byte_char(file: i32) -> Option<&'static str> {
    nth_of(&FILE_CHARS, file)
}

/// 段 `rank` を漢数字にする。[`number_to_kanji`] と同じ表で引くので、10〜18 も `十`〜`十八` になる。
pub fn rank_to_kanji(rank: i32) -> Option<&'static str> {
    nth_of(&KANJI_NUMBERS, rank)
}

/// 駒の種類を、指し手に書く名前にする。成った駒は `成銀` のように2字で書き、竜は `龍`。
pub const fn piece_type_to_string_for_move(kind: PieceType) -> &'static str {
    match kind {
        PieceType::King => "玉",
        PieceType::Rook => "飛",
        PieceType::Dragon => "龍",
        PieceType::Bishop => "角",
        PieceType::Horse => "馬",
        PieceType::Gold => "金",
        PieceType::Silver => "銀",
        PieceType::PromSilver => "成銀",
        PieceType::Knight => "桂",
        PieceType::PromKnight => "成桂",
        PieceType::Lance => "香",
        PieceType::PromLance => "成香",
        PieceType::Pawn => "歩",
        PieceType::PromPawn => "と",
    }
}

/// 駒の種類を、盤の図に書く1字にする。成った駒は `全`・`圭`・`杏`・`と` と書く。
pub const fn piece_type_to_string_for_board(kind: PieceType) -> &'static str {
    match kind {
        PieceType::PromSilver => "全",
        PieceType::PromKnight => "圭",
        PieceType::PromLance => "杏",
        _ => piece_type_to_string_for_move(kind),
    }
}

/// 特殊な指し手を表示の文字列（`投了`・`千日手` など）にする。名前だけの特殊な指し手は、その名前を返す。
///
/// 手番 `color` を渡すと、反則勝ちと反則負けを、どちらの反則負けか（`先手の反則負け`）で書く。`color` はその手を
/// 記録したときの手番で、反則勝ちはその相手の反則負け。
pub fn format_special_move(special: &SpecialMove, color: Option<Color>) -> String {
    let kind = match special {
        SpecialMove::Predefined(predefined) => predefined.kind(),
        SpecialMove::Any(any) => return any.name().to_owned(),
    };
    let text = match (kind, color) {
        (SpecialMoveType::FoulLose, Some(Color::Black))
        | (SpecialMoveType::FoulWin, Some(Color::White)) => "先手の反則負け",
        (SpecialMoveType::FoulLose, Some(Color::White))
        | (SpecialMoveType::FoulWin, Some(Color::Black)) => "後手の反則負け",
        (SpecialMoveType::Start, _) => "開始局面",
        (SpecialMoveType::Resign, _) => "投了",
        (SpecialMoveType::Interrupt, _) => "中断",
        (SpecialMoveType::MaxMoves, _) => "最大手数",
        (SpecialMoveType::Impass, _) => "持将棋",
        (SpecialMoveType::Draw, _) => "引き分け",
        (SpecialMoveType::RepetitionDraw, _) => "千日手",
        (SpecialMoveType::Mate, _) => "詰み",
        (SpecialMoveType::NoMate, _) => "不詰",
        (SpecialMoveType::Timeout, _) => "切れ負け",
        (SpecialMoveType::FoulWin, None) => "反則勝ち",
        (SpecialMoveType::FoulLose, None) => "反則負け",
        (SpecialMoveType::EnteringOfKing, _) => "入玉",
        (SpecialMoveType::WinByDefault, _) => "不戦勝",
        (SpecialMoveType::LoseByDefault, _) => "不戦敗",
        (SpecialMoveType::Try, _) => "トライ",
    };
    text.to_owned()
}

// `from` から `to` への向きの上下と左右の成分を、手番 `color` の側から見て返す。升が同じ線の上に無ければ、
// 上下にも左右にも動かないものとして扱う（tsshogi は向きを空の文字列にし、両方の成分を「動かない」にする）。
fn seen_by(color: Color, from: Square, to: Square) -> (VDirection, HDirection) {
    let direction = from.direction_to(to).map(|direction| match color {
        Color::Black => direction,
        Color::White => reverse_direction(direction),
    });
    (
        direction.map_or(VDirection::None, direction_to_v_direction),
        direction.map_or(HDirection::None, direction_to_h_direction),
    )
}

/// 指し手 `played` を局面 `position`（指す前の局面）で書くときに、同じ升へ動ける同じ駒と見分けるために付ける語を返す。
///
/// 語は `左`・`直`・`右` のどれかと `上`・`寄`・`引` のどれかを、この順に繋いだもの。打つ手は、盤に同じ升へ動ける
/// 同じ駒があるときだけ `打`。見分ける駒が無ければ空の文字列。指し手が合法かは見ない。
pub fn direction_modifier(played: Move, position: &Position) -> String {
    let piece = Piece::new(played.color(), played.piece_type());
    let from = match played.from() {
        MoveFrom::Square(square) => Some(square),
        MoveFrom::Drop(_) => None,
    };
    let others: Vec<_> = position
        .list_attackers_by_piece(played.to(), piece)
        .into_iter()
        .filter(|square| Some(*square) != from)
        .collect();
    let Some(from) = from else {
        // 盤に同じ升へ動ける同じ駒があるときは、駒台から打つことを書く。
        return if others.is_empty() { "" } else { "打" }.to_owned();
    };

    let (my_v, my_h) = seen_by(played.color(), from, played.to());
    let other_directions: Vec<_> = others
        .iter()
        .map(|square| seen_by(played.color(), *square, played.to()))
        .collect();
    // 左右の向きがこの手と同じ駒は、上下で見分ける。上下の向きが同じ駒は、左右で見分ける。
    let v_directions: Vec<VDirection> = other_directions
        .iter()
        .filter(|(_, h)| *h == my_h)
        .map(|(v, _)| *v)
        .collect();
    let h_directions: Vec<HDirection> = other_directions
        .iter()
        .filter(|(v, _)| *v == my_v)
        .map(|(_, h)| *h)
        .collect();

    let mut modifier = String::new();
    let mut no_vertical = false;
    if let Some(&first_h) = h_directions.first() {
        if matches!(played.piece_type(), PieceType::Horse | PieceType::Dragon) {
            // 馬と竜は2枚しか無いので「直」を使わない。
            if my_h == HDirection::Left
                || (my_h == HDirection::None && first_h == HDirection::Right)
            {
                modifier.push('右');
            } else if my_h == HDirection::Right
                || (my_h == HDirection::None && first_h == HDirection::Left)
            {
                modifier.push('左');
            }
        } else {
            match my_h {
                HDirection::Left => modifier.push('右'),
                HDirection::None => {
                    modifier.push('直');
                    // 後ろへ3方向に動けて3枚以上ある駒は無いので、「直」と上下の語を同時に使わない。
                    no_vertical = true;
                }
                HDirection::Right => modifier.push('左'),
            }
        }
    }
    if !no_vertical && (!v_directions.is_empty() || (h_directions.is_empty() && !others.is_empty()))
    {
        modifier.push(match my_v {
            VDirection::Down => '引',
            VDirection::None => '寄',
            VDirection::Up => '上',
        });
    }
    modifier
}

/// [`format_move`] の書き方の指定。既定は、直前の手が無く、手番の記号を `☗`・`☖` にする。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(default, rename_all = "camelCase")
)]
pub struct FormatMoveOptions {
    /// 直前の指し手。移動先がこの手と同じ升なら、升を `同　` と書く。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub last_move: Option<Move>,
    /// 真なら手番の記号を `▲`・`△` にする。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub compatible: bool,
}

/// 指し手 `played` を、局面 `position`（指す前の局面）で読む文字列（`☗７六歩`・`☖同　銀`・`☗５二銀右上成` など）にする。
///
/// 手番の記号、移動先の升（直前の手と同じ升なら `同　`）、駒の名前、相対表記（[`direction_modifier`]）、成るなら `成`、
/// 成れるのに成らないなら `不成` の順に繋ぐ。打は、盤に同じ升へ動ける同じ駒があるときだけ書く。指し手が合法かは見ない。
/// 盤の外の筋と段は、tsshogi と同じく `undefined` と書く。
pub fn format_move(position: &Position, played: Move, options: FormatMoveOptions) -> String {
    let mut text = String::from(match (played.color(), options.compatible) {
        (Color::Black, true) => "▲",
        (Color::Black, false) => "☗",
        (Color::White, true) => "△",
        (Color::White, false) => "☖",
    });
    push_square(&mut text, played.to(), options.last_move);
    text.push_str(piece_type_to_string_for_move(played.piece_type()));
    text.push_str(&direction_modifier(played, position));
    if let MoveFrom::Square(from) = played.from() {
        if played.promote() {
            text.push('成');
        } else if is_promotable(played.piece_type())
            && (is_promotable_rank(played.color(), from.rank())
                || is_promotable_rank(played.color(), played.to().rank()))
        {
            text.push_str("不成");
        }
    }
    text
}

// 移動先の升。直前の手と同じ升なら `同` と全角の空白。tsshogi は盤の外の筋と段を、表に無い値 `undefined` のまま繋ぐ。
pub(crate) fn push_square(text: &mut String, to: Square, last_move: Option<Move>) {
    if last_move.is_some_and(|last| last.to() == to) {
        text.push_str("同\u{3000}");
    } else {
        text.push_str(file_to_multi_byte_char(to.file()).unwrap_or("undefined"));
        text.push_str(rank_to_kanji(to.rank()).unwrap_or("undefined"));
    }
}

/// 指し手の並びを書いた文字列 `text` を、局面 `position` から読む。KI2 の指し手の書き方を読める。
///
/// 手は手番の記号（`▲△▼▽☗☖`）で区切る。空白（JS の `\s` と全角の空白）は読む前に除く。1手目の `同` は、
/// 直前の手 `last_move` の移動先にする。`投了` などの終局の語に当たると、そこで読むのをやめる。
/// 1手の後ろに続く文字は読まない（`７六歩xyz` は `７六歩`）。
///
/// 返すのは、読めた手の並びと、読めなかったときのエラー。エラーは読めなかった1手の文字列を持ち、並びはその手の前までの手。
/// 指し手が合法かは見ず、局面に確認せずに指せる手なら読む（tsshogi と同じく、持ち駒に無い駒を打つ手も読む）。
pub fn parse_moves(
    position: &Position,
    text: &str,
    last_move: Option<Move>,
) -> (Vec<Move>, Option<InvalidMoveError>) {
    let clean: String = text.chars().filter(|c| !is_js_space(*c)).collect();
    let mut current = position.clone();
    let mut played: Vec<Move> = Vec::new();
    for section in split_by_color_marks(&clean) {
        if is_ignored_word(section) {
            break;
        }
        let last = played.last().copied().or(last_move);
        match parse_one_move(&current, section, last) {
            Some(parsed)
                if current.do_move(
                    parsed,
                    DoMoveOption {
                        ignore_validation: true,
                    },
                ) =>
            {
                played.push(parsed);
            }
            _ => return (played, Some(InvalidMoveError::new(section))),
        }
    }
    (played, None)
}

const COLOR_MARKS: [char; 6] = ['▲', '△', '▼', '▽', '☗', '☖'];

/// 読み筋 `pv`（局面 `position` から指す手の並び）を、手ごとの [`format_move`] の文字列を繋いだ1つの文字列にする
/// （tsshogi の `formatPV`。`▲７六歩△３四歩▲２二角成△同　銀`）。
///
/// 手番の記号は `▲`・`△`（`compatible`）。2手目からは直前の手を渡すので、同じ升へ取り返す手は `同　` になる。1手目は
/// `同` にしない。手は確認せずに指し、指せない手（移動元の升に駒が無い）に当たると、その手までを書いて止める。
pub fn format_pv(position: &Position, pv: &[Move]) -> String {
    let mut text = String::new();
    let mut current = position.clone();
    let mut last_move = None;
    for &played in pv {
        text.push_str(&format_move(
            &current,
            played,
            FormatMoveOptions {
                last_move,
                compatible: true,
            },
        ));
        if !current.do_move(
            played,
            DoMoveOption {
                ignore_validation: true,
            },
        ) {
            break;
        }
        last_move = Some(played);
    }
    text
}

/// 読み筋を書いた文字列 `text` を、局面 `position` から読む（tsshogi の `parsePV`）。[`parse_moves`] の読めた手の並びで、
/// 読めなかった理由は返さない。理由が要るときは [`parse_moves`] を呼ぶ。
///
/// エンジンが送る USI の読み筋（`7g7f 3c3d`）は [`parse_usi_pv`] で読む。
pub fn parse_pv(position: &Position, text: &str) -> Vec<Move> {
    parse_moves(position, text, None).0
}

/// USI の指し手の並び `usi_moves`（エンジンの `info … pv` の後ろの手）を、局面 `position` から読む。tsshogi に無い。
///
/// 1手ずつ [`Position::create_move_by_usi`] で作り、[`Position::is_valid_move`] で合法かを見て指す。返すのは、読めた手の並びと、
/// 読めなかったときのエラー。エラーは読めなかった1手の文字列を持ち、並びはその手の前までの手。USI の指し手と読めない
/// （後ろに余計な字がある `7g7fx` を含む）、移動元に駒が無い、その局面で指せない（反則の手、別の局面の読み筋）のどれでも
/// 止め、どれだったかは分けない。日本語の表記は [`format_pv`] で書く。
pub fn parse_usi_pv<S: AsRef<str>>(
    position: &Position,
    usi_moves: impl IntoIterator<Item = S>,
) -> (Vec<Move>, Option<InvalidMoveError>) {
    let mut current = position.clone();
    let mut played: Vec<Move> = Vec::new();
    for usi_move in usi_moves {
        let usi_move = usi_move.as_ref();
        // `create_move_by_usi` は5文字目（成る手は6文字目）より後ろを読まないので、手の USI と欄が同じかを見る（`7g7fx`）。
        let created = current
            .create_move_by_usi(usi_move)
            .filter(|created| created.usi() == usi_move)
            .filter(|created| current.do_move(*created, DoMoveOption::default()));
        match created {
            Some(created) => played.push(created),
            None => return (played, Some(InvalidMoveError::new(usi_move))),
        }
    }
    (played, None)
}

// 手番の記号の前で区切る。先頭の字の前では区切らない。
fn split_by_color_marks(clean: &str) -> Vec<&str> {
    let mut sections = Vec::new();
    let mut start = 0;
    for (index, c) in clean.char_indices().skip(1) {
        if COLOR_MARKS.contains(&c) {
            sections.push(&clean[start..index]);
            start = index;
        }
    }
    if !clean.is_empty() {
        sections.push(&clean[start..]);
    }
    sections
}

// 先頭の1字（手番の記号）を除いて終局の語なら真。tsshogi は先頭の UTF-16 の1単位を除くので、先頭が
// サロゲートペアの字なら、残りが半端なサロゲートから始まり、どの語とも一致しない。
fn is_ignored_word(section: &str) -> bool {
    let mut chars = section.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.len_utf16() == 1
        && matches!(
            chars.as_str(),
            "中断"
                | "投了"
                | "持将棋"
                | "千日手"
                | "詰み"
                | "詰"
                | "不詰"
                | "切れ負け"
                | "反則勝ち"
                | "反則負け"
                | "入玉勝ち"
                | "不戦勝"
                | "不戦敗"
        )
}

// tsshogi の正規表現の駒の語。並びは正規表現の選択肢の順。
const PIECE_WORDS: [&str; 19] = [
    "王", "玉", "飛", "龍", "竜", "角", "馬", "金", "銀", "成銀", "全", "桂", "成桂", "圭", "香",
    "成香", "杏", "歩", "と",
];

fn take_word<'a>(rest: &'a str, words: &[&'static str]) -> Option<(&'static str, &'a str)> {
    words
        .iter()
        .find_map(|word| rest.strip_prefix(word).map(|after| (*word, after)))
}

fn is_square_char(c: char) -> bool {
    matches!(c, '１'..='９' | '1'..='9') || "一二三四五六七八九".contains(c)
}

struct MoveWords<'a> {
    to: &'a str,
    piece: &'static str,
    horizontal: &'static str,
    vertical: &'static str,
    promote_or_drop: &'static str,
    from: Option<Square>,
}

// 1手の文字列の頭から、移動先・駒・相対表記・成か不成か打・移動元を読む。末尾の残りは見ない（tsshogi の正規表現は
// 末尾に `$` を持たない）。
fn read_move_words(section: &str) -> Option<MoveWords<'_>> {
    let rest = section
        .strip_prefix(|c: char| COLOR_MARKS.contains(&c))
        .unwrap_or(section);
    let mut chars = rest.chars();
    let (to, rest) = match (chars.next(), chars.next()) {
        (Some(file), Some(rank)) if is_square_char(file) && is_square_char(rank) => {
            let length = file.len_utf8() + rank.len_utf8();
            (&rest[..length], &rest[length..])
        }
        _ => ("同", rest.strip_prefix('同')?),
    };
    let (piece, rest) = take_word(rest, &PIECE_WORDS)?;
    let (horizontal, rest) = take_word(rest, &["左", "直", "右"]).unwrap_or(("", rest));
    let (vertical, rest) = take_word(rest, &["引", "寄", "上"]).unwrap_or(("", rest));
    let (promote_or_drop, rest) = take_word(rest, &["成", "不成", "打"]).unwrap_or(("", rest));
    let from = match rest.as_bytes() {
        [b'(', file @ b'1'..=b'9', rank @ b'1'..=b'9', b')', ..] => {
            Some(Square::new(i32::from(file - b'0'), i32::from(rank - b'0')))
        }
        _ => None,
    };
    Some(MoveWords {
        to,
        piece,
        horizontal,
        vertical,
        promote_or_drop,
        from,
    })
}

// 1手を局面 `position` の手にする。読めなければ `None`。
fn parse_one_move(position: &Position, section: &str, last_move: Option<Move>) -> Option<Move> {
    let words = read_move_words(section)?;
    let kind = string_to_piece_type(words.piece)?;
    let to = if words.to == "同" {
        last_move?.to()
    } else {
        let mut digits = words.to.chars().map(|c| string_to_number(&c.to_string()));
        Square::new(digits.next()??, digits.next()??)
    };
    let from = if words.promote_or_drop == "打" {
        MoveFrom::Drop(kind)
    } else if let Some(from) = words.from {
        MoveFrom::Square(from)
    } else {
        from_by_words(position, &words, kind, to)?
    };
    let created = position.create_move(from, to)?;
    Some(if words.promote_or_drop == "成" {
        created.with_promote()
    } else {
        created
    })
}

// 移動元の升を、同じ升へ動ける同じ駒のうち、相対表記の語に合うものから選ぶ。合う駒が無く、その駒を持っていれば打つ手。
fn from_by_words(
    position: &Position,
    words: &MoveWords,
    kind: PieceType,
    to: Square,
) -> Option<MoveFrom> {
    let color = position.color();
    let is_horse_or_dragon = matches!(kind, PieceType::Horse | PieceType::Dragon);
    let mut squares: Vec<Square> = position
        .list_attackers_by_piece(to, Piece::new(color, kind))
        .into_iter()
        .filter(|&square| {
            let (v, h) = seen_by(color, square, to);
            let excluded_by_vertical = match words.vertical {
                "引" => v != VDirection::Down,
                "寄" => v != VDirection::None,
                "上" => v != VDirection::Up,
                _ => false,
            };
            let excluded_by_horizontal = match (words.horizontal, is_horse_or_dragon) {
                ("直", _) => h != HDirection::None || v != VDirection::Up,
                // 馬と竜は、「左」「右」でも真っ直ぐ動くことがあるので、逆へ動くものだけを除く。
                ("左", true) => h == HDirection::Left,
                ("右", true) => h == HDirection::Right,
                ("左", false) => h != HDirection::Right,
                ("右", false) => h != HDirection::Left,
                _ => false,
            };
            !excluded_by_vertical && !excluded_by_horizontal
        })
        .collect();
    if squares.len() == 2 && is_horse_or_dragon {
        // 馬と竜で1枚に絞れなければ、真っ直ぐ動くものを除く。
        squares.retain(|&square| seen_by(color, square, to).1 != HDirection::None);
    }
    match squares.as_slice() {
        [only] => Some(MoveFrom::Square(*only)),
        // tsshogi は玉と成った駒の持ち駒の枚数を NaN とし、0 でないので持っているとみなす（DIFF-001 と同じく打てる方）。
        [] if !HAND_PIECE_TYPES.contains(&kind) || position.hand(color).count(kind) != 0 => {
            Some(MoveFrom::Drop(kind))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::position::InitialPositionSfen;

    fn position(sfen: &str) -> Position {
        Position::from_sfen(sfen).unwrap()
    }

    fn played(position: &Position, from: (i32, i32), to: (i32, i32)) -> Move {
        position
            .create_move(
                MoveFrom::Square(Square::new(from.0, from.1)),
                Square::new(to.0, to.1),
            )
            .unwrap()
    }

    // 金が4枚、５七へ動ける局面。上下で1枚に決まる手は上下だけ、横に並ぶ2枚は左右だけで書き、書いた文字列から同じ手を読む。
    #[test]
    fn three_or_more_pieces_moving_to_the_same_square_are_told_apart_and_read_back() {
        let before = position("4k4/9/9/9/9/3GGG3/3G1G3/4G4/4K4 b - 1");
        for (from, written) in [
            ((5, 6), "☗５七金引"),
            ((6, 7), "☗５七金左"),
            ((4, 7), "☗５七金右"),
            ((5, 8), "☗５七金上"),
        ] {
            let golds = played(&before, from, (5, 7));
            assert_eq!(
                format_move(&before, golds, FormatMoveOptions::default()),
                written
            );
            assert_eq!(parse_moves(&before, written, None), (vec![golds], None));
        }
    }

    // 駒落ちは上手（後手）から指すので、1手目に後手の記号を付ける（R-RULE-006）。
    #[test]
    fn the_first_move_of_a_handicap_game_is_written_for_white() {
        let before = position(InitialPositionSfen::HANDICAP_2PIECES);
        let pawn = played(&before, (3, 3), (3, 4));
        assert_eq!(
            format_move(&before, pawn, FormatMoveOptions::default()),
            "☖３四歩"
        );
        let gold = played(&before, (6, 1), (5, 2));
        assert_eq!(
            format_move(&before, gold, FormatMoveOptions::default()),
            "☖５二金右"
        );
        let text = "△３四歩▲７六歩△５二金右";
        let (moves, error) = parse_moves(&before, text, None);
        assert_eq!(error, None);
        assert_eq!(moves.len(), 3);
        assert_eq!((moves[0], moves[2]), (pawn, gold));
    }

    // DIFF-017: tsshogi は表を普通のオブジェクトで引くので、これらの語には `Object.prototype` の値を返す。
    // 数でも駒の種類でもないので、Rust は `None` を返す。
    #[test]
    fn names_of_object_prototype_are_neither_numbers_nor_pieces() {
        for name in ["toString", "__proto__", "constructor", "hasOwnProperty"] {
            assert_eq!(string_to_number(name), None, "{name}");
            assert_eq!(string_to_piece_type(name), None, "{name}");
        }
    }

    #[test]
    fn a_usi_pv_is_read_until_a_move_that_cannot_be_played() {
        let position = Position::new();
        let (moves, error) = parse_usi_pv(&position, ["7g7f", "3c3d", "8h2b+", "3a2b"]);
        assert_eq!(moves.len(), 4);
        assert!(error.is_none());
        assert_eq!(
            format_pv(&position, &moves),
            "▲７六歩△３四歩▲２二角成△同　銀"
        );
        for (pv, read) in [
            (vec!["7g7f", "xx", "3c3d"], 1),
            (vec!["7g7f", "5e5d"], 1),
            (vec!["7g7f", "3c3d", "2h2b"], 2),
            (vec!["5i4i", "3c3d"], 0),
            (vec!["P*5e"], 0),
            (vec!["7g7f", ""], 1),
            (vec!["7g7fx", "3c3d"], 0),
            (vec!["7g7f", "3c3d", "8h2b+x"], 2),
            (vec!["7g7f+"], 0),
        ] {
            let (moves, error) = parse_usi_pv(&position, pv.iter().copied());
            assert_eq!(moves.len(), read, "{pv:?}");
            assert_eq!(error, Some(InvalidMoveError::new(pv[read])), "{pv:?}");
        }
    }

    #[test]
    fn a_usi_pv_takes_owned_strings() {
        let pv: Vec<String> = vec!["7g7f".to_owned(), "3c3d".to_owned()];
        assert_eq!(parse_usi_pv(&Position::new(), &pv).0.len(), 2);
    }
}
