//! 指し手と読み筋の、日本語の表記。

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

/// 1〜9 の数字（半角、全角、漢数字）と、十〜十八の漢数字を読む。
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

/// 駒の名前を読む。`王`、`竜`、`全`、`圭`、`杏` も読む。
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

/// 1〜18 を漢数字にする。範囲の外なら `None` を返す。
pub fn number_to_kanji(n: i32) -> Option<&'static str> {
    nth_of(&KANJI_NUMBERS, n)
}

/// 筋を全角の数字にする。1〜9 の外なら `None` を返す。
pub fn file_to_multi_byte_char(file: i32) -> Option<&'static str> {
    nth_of(&FILE_CHARS, file)
}

/// 段を漢数字にする。範囲の外なら `None` を返す。
pub fn rank_to_kanji(rank: i32) -> Option<&'static str> {
    nth_of(&KANJI_NUMBERS, rank)
}

/// 指し手の表記に使う駒の名前（`成銀`、`龍`）を返す。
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

/// 盤面の図に使う1文字の駒の名前（`全`、`龍`）を返す。
pub const fn piece_type_to_string_for_board(kind: PieceType) -> &'static str {
    match kind {
        PieceType::PromSilver => "全",
        PieceType::PromKnight => "圭",
        PieceType::PromLance => "杏",
        _ => piece_type_to_string_for_move(kind),
    }
}

/// 特殊な指し手の表記を返す。
///
/// `color` は手番の側。渡すと、反則は「先手の反則負け」のように、負けた側を示す表記になる。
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

/// `from` から `to` への方向の成分を、`color` の側から見た向きで返す。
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

/// 同じ種類の複数の駒が移動先に動ける場合に、指し手を区別する語（`右`、`左`、`直`、`上`、`引`、`寄`、`打`）を返す。
///
/// 区別が必要なければ空の文字列を返す。`position` は指す前の局面。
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
        return if others.is_empty() { "" } else { "打" }.to_owned();
    };

    let (my_v, my_h) = seen_by(played.color(), from, played.to());
    let other_directions: Vec<_> = others
        .iter()
        .map(|square| seen_by(played.color(), *square, played.to()))
        .collect();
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
        // 馬と龍は2枚しかないため、「直」を使わなくても「右」と「左」で決まる。
        if matches!(played.piece_type(), PieceType::Horse | PieceType::Dragon) {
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
            // 後ろの3方向から動けて3枚以上ある駒はないため、「直」に上下の語を加えなくても1枚に決まる。
            match my_h {
                HDirection::Left => modifier.push('右'),
                HDirection::None => {
                    modifier.push('直');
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

/// [`format_move`] の設定。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(default, rename_all = "camelCase")
)]
pub struct FormatMoveOptions {
    /// 直前の指し手。移動先が同じなら「同」と書く。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub last_move: Option<Move>,
    /// 真なら、手番の記号に `☗` と `☖` ではなく `▲` と `△` を使う。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub compatible: bool,
}

/// 指し手を日本語の表記（`☗７六歩`、`☖同　銀右不成`）にする。`position` は指す前の局面。
///
/// 成れる手で成らない場合は「不成」を付ける（R-NOT-005）。合法手かどうかは検査しない。
/// 移動先が盤の外なら、筋と段を `undefined` と書く。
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

/// 移動先を `text` の末尾に加える。直前の手と移動先が同じなら `同　` と書く。
pub(crate) fn push_square(text: &mut String, to: Square, last_move: Option<Move>) {
    if last_move.is_some_and(|last| last.to() == to) {
        text.push_str("同\u{3000}");
    } else {
        text.push_str(file_to_multi_byte_char(to.file()).unwrap_or("undefined"));
        text.push_str(rank_to_kanji(to.rank()).unwrap_or("undefined"));
    }
}

/// 日本語の表記で続けて書かれた指し手を読む。`last_move` は、最初の「同」が指す直前の指し手。
///
/// 指し手は手番の記号で区切る。1手の後に続く余分な文字は無視する（`７六歩xyz` は `７六歩`）。
/// 合法手かどうかは検査しない。終局の語（`投了` など）で読み終える。
/// 読めない指し手があれば、その前までの指し手とエラーを返す。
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

/// 読み筋を、日本語の表記の指し手を続けた文字列にする。`position` は最初の手を指す前の局面。
///
/// 移動元に駒がない手があれば、その手までを書く。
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

/// 日本語の表記の読み筋を読む。読めない指し手があれば、その前までを返す。理由が必要なら [`parse_moves`] を使う。
pub fn parse_pv(position: &Position, text: &str) -> Vec<Move> {
    parse_moves(position, text, None).0
}

/// USI の指し手の並びを、`position` から指し進めて読む。
///
/// 合法手でない手か、余分な文字のある手があれば、その前までの指し手とエラーを返す。
pub fn parse_usi_pv<S: AsRef<str>>(
    position: &Position,
    usi_moves: impl IntoIterator<Item = S>,
) -> (Vec<Move>, Option<InvalidMoveError>) {
    let mut current = position.clone();
    let mut played: Vec<Move> = Vec::new();
    for usi_move in usi_moves {
        let usi_move = usi_move.as_ref();
        let created = current
            .create_move_by_usi(usi_move)
            .filter(|created| created.is_usi(usi_move))
            .filter(|created| current.do_move(*created, DoMoveOption::default()));
        match created {
            Some(created) => played.push(created),
            None => return (played, Some(InvalidMoveError::new(usi_move))),
        }
    }
    (played, None)
}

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

/// 先頭の1文字を除いた残りが、終局の語なら真を返す。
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

/// 指し手の表記を語に分けたもの。書かれていない語は空の文字列になる。
struct MoveWords<'a> {
    to: &'a str,
    piece: &'static str,
    horizontal: &'static str,
    vertical: &'static str,
    promote_or_drop: &'static str,
    from: Option<Square>,
}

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

/// 相対表記の語から移動元を決める。盤の駒が1つに決まらず、打つ手でもなければ `None` を返す。
///
/// 動ける駒が盤になければ、打つ手とする。玉と成駒は、持ち駒の枚数を見ない。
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
                ("左", true) => h == HDirection::Left,
                ("右", true) => h == HDirection::Right,
                ("左", false) => h != HDirection::Right,
                ("右", false) => h != HDirection::Left,
                _ => false,
            };
            !excluded_by_vertical && !excluded_by_horizontal
        })
        .collect();
    // 馬と龍は「直」を使わず、真っすぐ動く駒にも「左」「右」を書く（R-NOT-004）。1枚に決まらなければ、横にも動く方を選ぶ。
    if squares.len() == 2 && is_horse_or_dragon {
        squares.retain(|&square| seen_by(color, square, to).1 != HDirection::None);
    }
    match squares.as_slice() {
        [only] => Some(MoveFrom::Square(*only)),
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

    /// R-RULE-006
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
