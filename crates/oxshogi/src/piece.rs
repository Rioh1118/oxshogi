//! 駒の種類と、手番を持つ駒。

use crate::color::{reverse_color, Color};

/// 駒の種類。手番を持たない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(rename_all = "camelCase")
)]
pub enum PieceType {
    /// 歩
    Pawn,
    /// 香
    Lance,
    /// 桂
    Knight,
    /// 銀
    Silver,
    /// 金
    Gold,
    /// 角
    Bishop,
    /// 飛
    Rook,
    /// 玉
    King,
    /// と
    PromPawn,
    /// 成香
    PromLance,
    /// 成桂
    PromKnight,
    /// 成銀
    PromSilver,
    /// 馬
    Horse,
    /// 竜
    Dragon,
}

/// 駒の種類の全部。成っていない駒、成った駒の順に並ぶ。
pub const PIECE_TYPES: [PieceType; 14] = [
    PieceType::Pawn,
    PieceType::Lance,
    PieceType::Knight,
    PieceType::Silver,
    PieceType::Gold,
    PieceType::Bishop,
    PieceType::Rook,
    PieceType::King,
    PieceType::PromPawn,
    PieceType::PromLance,
    PieceType::PromKnight,
    PieceType::PromSilver,
    PieceType::Horse,
    PieceType::Dragon,
];

/// 持ち駒になる駒の種類。玉と成った駒を除く。
pub const HAND_PIECE_TYPES: [PieceType; 7] = [
    PieceType::Pawn,
    PieceType::Lance,
    PieceType::Knight,
    PieceType::Silver,
    PieceType::Gold,
    PieceType::Bishop,
    PieceType::Rook,
];

/// 成れる駒の種類なら真を返す。金・玉・成った駒は偽。
pub const fn is_promotable(kind: PieceType) -> bool {
    matches!(
        kind,
        PieceType::Pawn
            | PieceType::Lance
            | PieceType::Knight
            | PieceType::Silver
            | PieceType::Bishop
            | PieceType::Rook
    )
}

/// 成った駒の種類を返す。成れない駒の種類はそのまま返す。
pub const fn promoted_piece_type(kind: PieceType) -> PieceType {
    match kind {
        PieceType::Pawn => PieceType::PromPawn,
        PieceType::Lance => PieceType::PromLance,
        PieceType::Knight => PieceType::PromKnight,
        PieceType::Silver => PieceType::PromSilver,
        PieceType::Bishop => PieceType::Horse,
        PieceType::Rook => PieceType::Dragon,
        other => other,
    }
}

/// 成る前の駒の種類を返す。成っていない駒の種類はそのまま返す。
pub const fn unpromoted_piece_type(kind: PieceType) -> PieceType {
    match kind {
        PieceType::PromPawn => PieceType::Pawn,
        PieceType::PromLance => PieceType::Lance,
        PieceType::PromKnight => PieceType::Knight,
        PieceType::PromSilver => PieceType::Silver,
        PieceType::Horse => PieceType::Bishop,
        PieceType::Dragon => PieceType::Rook,
        other => other,
    }
}

/// 駒の種類の SFEN の文字を、先手の駒の大文字で返す（`P`、`+B` など）。
pub const fn piece_type_to_sfen(kind: PieceType) -> &'static str {
    match kind {
        PieceType::Pawn => "P",
        PieceType::Lance => "L",
        PieceType::Knight => "N",
        PieceType::Silver => "S",
        PieceType::Gold => "G",
        PieceType::Bishop => "B",
        PieceType::Rook => "R",
        PieceType::King => "K",
        PieceType::PromPawn => "+P",
        PieceType::PromLance => "+L",
        PieceType::PromKnight => "+N",
        PieceType::PromSilver => "+S",
        PieceType::Horse => "+B",
        PieceType::Dragon => "+R",
    }
}

/// 後手の駒の SFEN の文字。先手の文字を小文字にしたもの。
const fn white_sfen(kind: PieceType) -> &'static str {
    match kind {
        PieceType::Pawn => "p",
        PieceType::Lance => "l",
        PieceType::Knight => "n",
        PieceType::Silver => "s",
        PieceType::Gold => "g",
        PieceType::Bishop => "b",
        PieceType::Rook => "r",
        PieceType::King => "k",
        PieceType::PromPawn => "+p",
        PieceType::PromLance => "+l",
        PieceType::PromKnight => "+n",
        PieceType::PromSilver => "+s",
        PieceType::Horse => "+b",
        PieceType::Dragon => "+r",
    }
}

/// 手番を持つ駒。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify)
)]
pub struct Piece {
    color: Color,
    #[cfg_attr(feature = "tsify", serde(rename = "type"))]
    kind: PieceType,
}

impl Piece {
    /// 手番 `color` の、種類 `kind` の駒を作る。
    pub const fn new(color: Color, kind: PieceType) -> Self {
        Self { color, kind }
    }

    /// 手番。
    pub const fn color(self) -> Color {
        self.color
    }

    /// 手番を `color` に書き換える。
    pub fn set_color(&mut self, color: Color) {
        self.color = color;
    }

    /// 駒の種類。
    pub const fn kind(self) -> PieceType {
        self.kind
    }

    /// 駒の種類を `kind` に書き換える。
    pub fn set_kind(&mut self, kind: PieceType) {
        self.kind = kind;
    }

    /// 同じ種類の先手の駒を返す。
    pub const fn black(self) -> Self {
        self.with_color(Color::Black)
    }

    /// 同じ種類の後手の駒を返す。
    pub const fn white(self) -> Self {
        self.with_color(Color::White)
    }

    /// 同じ種類の、手番 `color` の駒を返す。
    pub const fn with_color(self, color: Color) -> Self {
        Self::new(color, self.kind)
    }

    /// 成った駒を返す。成れない駒はそのまま返す。
    pub const fn promoted(self) -> Self {
        Self::new(self.color, promoted_piece_type(self.kind))
    }

    /// 成る前の駒を返す。成っていない駒はそのまま返す。
    pub const fn unpromoted(self) -> Self {
        Self::new(self.color, unpromoted_piece_type(self.kind))
    }

    /// 成れる駒なら真を返す。
    pub const fn is_promotable(self) -> bool {
        is_promotable(self.kind)
    }

    /// 手番と種類を1つ回した駒を返す。
    ///
    /// 先手の歩 → 先手のと → 後手の歩 → 後手のと → 先手の歩、の順に回る。成れない金と玉は手番だけを変える。
    pub const fn rotate(self) -> Self {
        if self.is_promotable() {
            self.promoted()
        } else {
            Self::new(reverse_color(self.color), unpromoted_piece_type(self.kind))
        }
    }

    /// 手番と種類を1つの文字列で表す ID（`black_pawn`、`white_promLance` など）。
    ///
    /// 手番の `black`・`white` と、駒の種類の JS の値（`pawn`・`promLance` など）を `_` で繋ぐ。
    pub fn id(self) -> String {
        let color = match self.color {
            Color::Black => "black",
            Color::White => "white",
        };
        let kind = match self.kind {
            PieceType::Pawn => "pawn",
            PieceType::Lance => "lance",
            PieceType::Knight => "knight",
            PieceType::Silver => "silver",
            PieceType::Gold => "gold",
            PieceType::Bishop => "bishop",
            PieceType::Rook => "rook",
            PieceType::King => "king",
            PieceType::PromPawn => "promPawn",
            PieceType::PromLance => "promLance",
            PieceType::PromKnight => "promKnight",
            PieceType::PromSilver => "promSilver",
            PieceType::Horse => "horse",
            PieceType::Dragon => "dragon",
        };
        format!("{color}_{kind}")
    }

    /// SFEN の駒の文字。先手は大文字、後手は小文字（`P`、`+r` など）。
    pub const fn sfen(self) -> &'static str {
        match self.color {
            Color::Black => piece_type_to_sfen(self.kind),
            Color::White => white_sfen(self.kind),
        }
    }

    /// `sfen` が SFEN の駒の文字なら真を返す。
    pub fn is_valid_sfen(sfen: &str) -> bool {
        Self::from_sfen(sfen).is_some()
    }

    /// SFEN の駒の文字を読む。読めなければ `None` を返す。
    pub fn from_sfen(sfen: &str) -> Option<Self> {
        match *sfen.as_bytes() {
            [letter] => Self::from_sfen_letter(false, letter),
            [b'+', letter] => Self::from_sfen_letter(true, letter),
            _ => None,
        }
    }

    /// `+` の有無 `promoted` と駒の文字1バイト `letter` を、SFEN の駒として読む。読めなければ `None`。
    pub(crate) fn from_sfen_letter(promoted: bool, letter: u8) -> Option<Self> {
        let table = if promoted {
            &PROMOTED_SFEN_LETTERS
        } else {
            &SFEN_LETTERS
        };
        table.get(usize::from(letter)).copied().flatten()
    }
}

/// SFEN の駒の文字（ASCII）から引く駒。`+` の付かない文字の表。
const SFEN_LETTERS: [Option<Piece>; 128] = sfen_letter_table(false);
/// `+` の後ろの文字の表。
const PROMOTED_SFEN_LETTERS: [Option<Piece>; 128] = sfen_letter_table(true);

// 定数を作るときだけ走る。添字は 128 より小さい。
#[allow(clippy::indexing_slicing)]
const fn sfen_letter_table(promoted: bool) -> [Option<Piece>; 128] {
    let mut table = [None; 128];
    let mut letter = 0u8;
    while letter < 128 {
        let kind = match (letter.to_ascii_uppercase(), promoted) {
            (b'P', false) => Some(PieceType::Pawn),
            (b'L', false) => Some(PieceType::Lance),
            (b'N', false) => Some(PieceType::Knight),
            (b'S', false) => Some(PieceType::Silver),
            (b'G', false) => Some(PieceType::Gold),
            (b'B', false) => Some(PieceType::Bishop),
            (b'R', false) => Some(PieceType::Rook),
            (b'K', false) => Some(PieceType::King),
            (b'P', true) => Some(PieceType::PromPawn),
            (b'L', true) => Some(PieceType::PromLance),
            (b'N', true) => Some(PieceType::PromKnight),
            (b'S', true) => Some(PieceType::PromSilver),
            (b'B', true) => Some(PieceType::Horse),
            (b'R', true) => Some(PieceType::Dragon),
            _ => None,
        };
        if let Some(kind) = kind {
            let color = if letter.is_ascii_uppercase() {
                Color::Black
            } else {
                Color::White
            };
            table[letter as usize] = Some(Piece::new(color, kind));
        }
        letter += 1;
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    const OBJECT_PROTOTYPE_NAMES: [&str; 4] =
        ["toString", "__proto__", "constructor", "hasOwnProperty"];

    /// 書き手の文字（`Piece::sfen`）を全部読み戻せて、それ以外の1〜2バイトの文字列は読まない。
    #[test]
    fn from_sfen_reads_exactly_the_strings_sfen_writes() {
        let written: Vec<(String, Piece)> = [Color::Black, Color::White]
            .into_iter()
            .flat_map(|color| PIECE_TYPES.map(|kind| Piece::new(color, kind)))
            .map(|piece| (piece.sfen().to_owned(), piece))
            .collect();
        assert_eq!(written.len(), 28);
        for (sfen, piece) in &written {
            assert_eq!(Piece::from_sfen(sfen), Some(*piece), "{sfen}");
        }
        let mut others = vec![
            String::new(),
            "PP".to_owned(),
            "++P".to_owned(),
            "+".to_owned(),
        ];
        for first in 0..=u8::MAX {
            let first = char::from(first);
            others.push(first.to_string());
            others.push(format!("+{first}"));
        }
        for other in others
            .iter()
            .filter(|other| !written.iter().any(|(sfen, _)| sfen == *other))
        {
            assert_eq!(Piece::from_sfen(other), None, "{other:?}");
        }
    }

    // JS で表を普通のオブジェクトで引くと駒と読んでしまう名前も、ほかの文字列と同じく読めない文字列として扱う。
    #[test]
    fn names_of_object_prototype_are_not_sfen_pieces() {
        for name in OBJECT_PROTOTYPE_NAMES {
            assert!(!Piece::is_valid_sfen(name), "{name}");
            assert_eq!(Piece::from_sfen(name), None, "{name}");
        }
    }
}
