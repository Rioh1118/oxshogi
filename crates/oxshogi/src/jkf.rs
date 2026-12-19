//! JSON 棋譜フォーマット（JKF）。棋譜の木（[`Record`]）と JKF の間を読み書きする。

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

use serde::de::{self, MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};
use serde_repr::{Deserialize_repr, Serialize_repr};

use crate::board::Board;
use crate::color::Color;
use crate::csa::{csa_special_move_name, special_move_by_name};
use crate::hand::Hand;
use crate::helpers::keyed_entries::KeyedEntries;
use crate::kakinoki::{
    handicap_name, handicap_sfen, kakinoki_to_metadata_key, metadata_key_to_kakinoki,
};
use crate::moves::{
    any_special_move, special_move, Move, MoveFrom, MoveOrSpecialMove, SpecialMove, SpecialMoveType,
};
use crate::piece::{is_promotable, Piece, PieceType, HAND_PIECE_TYPES};
use crate::position::{is_promotable_rank, DoMoveOption, InitialPositionSfen, Position};
use crate::record::{ElapsedTotals, Node, NodeId, Record, RecordMetadata};
use crate::square::Square;
use crate::text::direction_modifier;

mod forks;
mod json;

use forks::Builder;

/// JKF の棋譜。
///
/// 片付け（`Drop`）は、分岐の入れ子の深さで再帰しない。そのため欄を値で取り出せない。取り出すには `std::mem::take` を使う。
/// 取り出した手の並び（`moves`）とその複製は、`Jkf` の外で片付けると入れ子の1段ごとに再帰する。深い分岐の手の並びは、`Jkf` に入れ直してから片付ける。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Jkf {
    /// 見出し。キーは KIF の見出しの語（`先手` など）か、利用者の語。
    pub header: JkfHeader,
    /// 開始局面。無ければ平手。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial: Option<JkfInitial>,
    /// 手の並び。`moves[0]` は手を持たず、開始局面のコメントを持つ（R-JKF-001）。
    pub moves: Vec<JkfMoveWithForksAndInfo>,
}

/// JKF の見出し。キーと値の組を、JS のオブジェクトと同じ順に持つ。
///
/// 順は、配列の添字になる数字のキー（`0`・`1`・… で、先頭に `0` を付けないもの）が小さい順に先、ほかのキーが
/// 初めて入れた順に後。JS の `JSON.parse` と `JSON.stringify` が並べる順で、この順に見出しを読み書きする。
/// 文字列から読むときは、文字列に書かれた順に入れる。同じキーが2回あれば読まない。
#[derive(Clone, PartialEq, Eq, Default)]
pub struct JkfHeader {
    // 配列の添字になるキー。添字の小さい順に並ぶ。
    indexed: BTreeMap<u32, (String, String)>,
    // ほかのキー。入れた順に並ぶ。
    named: KeyedEntries,
}

impl JkfHeader {
    /// 空の見出しを作る。
    pub fn new() -> Self {
        Self::default()
    }

    /// キー `key` の値。無ければ `None`。
    pub fn get(&self, key: &str) -> Option<&str> {
        match array_index(key) {
            Some(index) => self.indexed.get(&index).map(|(_, value)| value.as_str()),
            None => self.named.get(key),
        }
    }

    /// キー `key` の値を `value` にする。既にあるキーは、並ぶ順を変えずに値だけを替える（JS の代入と同じ）。
    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        match array_index(&key) {
            Some(index) => {
                self.indexed.insert(index, (key, value));
            }
            None => self.named.insert(key, value),
        }
    }

    /// キーと値の組を、JS のオブジェクトと同じ順に返す。
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.indexed
            .values()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .chain(self.named.iter())
    }

    /// キーの数。
    pub fn len(&self) -> usize {
        self.indexed.len() + self.named.len()
    }

    /// キーが無ければ真。
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl fmt::Debug for JkfHeader {
    // 2つの表に分けて持つことを見せず、JS のオブジェクトと同じ順の組の並びとして書く。
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let entries: Vec<(&str, &str)> = self.iter().collect();
        f.debug_struct("JkfHeader")
            .field("entries", &entries)
            .finish()
    }
}

/// JS のオブジェクトで、配列の添字として先に並ぶキーなら、その数。0 以上 2^32 - 2 以下の数を、先頭に 0 を付けずに書いたもの。
fn array_index(key: &str) -> Option<u32> {
    let canonical = !key.is_empty()
        && key.bytes().all(|byte| byte.is_ascii_digit())
        && (key == "0" || !key.starts_with('0'));
    if !canonical {
        return None;
    }
    key.parse::<u32>().ok().filter(|index| *index != u32::MAX)
}

impl Serialize for JkfHeader {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.len()))?;
        for (key, value) in self.iter() {
            map.serialize_entry(key, value)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for JkfHeader {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct HeaderVisitor;

        impl<'de> Visitor<'de> for HeaderVisitor {
            type Value = JkfHeader;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("文字列の値を持つオブジェクト")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<JkfHeader, A::Error> {
                let mut header = JkfHeader::new();
                while let Some((key, value)) = map.next_entry::<String, String>()? {
                    if header.get(&key).is_some() {
                        return Err(de::Error::custom(format!("見出しのキー {key:?} が2回ある")));
                    }
                    header.insert(key, value);
                }
                Ok(header)
            }
        }

        deserializer.deserialize_map(HeaderVisitor)
    }
}

/// JKF の開始局面。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JkfInitial {
    /// 手合割の名前（`HIRATE`・`KY` など）。名前の無い局面は `OTHER`。
    pub preset: String,
    /// `OTHER` の局面。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<JkfInitialData>,
}

/// JKF の名前の無い開始局面。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JkfInitialData {
    /// 手番。
    pub color: JkfColor,
    /// 盤。
    pub board: JkfBoard,
    /// 先手と後手の持ち駒。
    pub hands: JkfHands,
}

/// JKF の盤。升の配列の配列か、オブジェクト。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum JkfBoard {
    /// `squares[x - 1][y - 1]` が x 筋 y 段の升。
    Squares(Vec<Vec<JkfSquare>>),
    /// 升の配列でない盤。読むときは駒の無い盤として扱う。
    Object(Map<String, Value>),
}

/// JKF の升。駒が無ければ両方とも `None`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct JkfSquare {
    /// 駒の手番。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<JkfColor>,
    /// 駒の種類。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<JkfKind>,
}

/// 先手と後手の持ち駒。
pub type JkfHands = [JkfHand; 2];

/// JKF の持ち駒。駒の種類ごとの枚数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct JkfHand {
    #[serde(rename = "FU", default, skip_serializing_if = "Option::is_none")]
    pub fu: Option<i32>,
    #[serde(rename = "KY", default, skip_serializing_if = "Option::is_none")]
    pub ky: Option<i32>,
    #[serde(rename = "KE", default, skip_serializing_if = "Option::is_none")]
    pub ke: Option<i32>,
    #[serde(rename = "GI", default, skip_serializing_if = "Option::is_none")]
    pub gi: Option<i32>,
    #[serde(rename = "KI", default, skip_serializing_if = "Option::is_none")]
    pub ki: Option<i32>,
    #[serde(rename = "KA", default, skip_serializing_if = "Option::is_none")]
    pub ka: Option<i32>,
    #[serde(rename = "HI", default, skip_serializing_if = "Option::is_none")]
    pub hi: Option<i32>,
    #[serde(rename = "OU", default, skip_serializing_if = "Option::is_none")]
    pub ou: Option<i32>,
    #[serde(rename = "TO", default, skip_serializing_if = "Option::is_none")]
    pub to: Option<i32>,
    #[serde(rename = "NY", default, skip_serializing_if = "Option::is_none")]
    pub ny: Option<i32>,
    #[serde(rename = "NK", default, skip_serializing_if = "Option::is_none")]
    pub nk: Option<i32>,
    #[serde(rename = "NG", default, skip_serializing_if = "Option::is_none")]
    pub ng: Option<i32>,
    #[serde(rename = "UM", default, skip_serializing_if = "Option::is_none")]
    pub um: Option<i32>,
    #[serde(rename = "RY", default, skip_serializing_if = "Option::is_none")]
    pub ry: Option<i32>,
}

impl JkfHand {
    /// 駒の種類 `kind` の枚数の欄。欄が無ければ `None`。
    pub fn count(&self, kind: JkfKind) -> Option<i32> {
        match kind {
            JkfKind::Fu => self.fu,
            JkfKind::Ky => self.ky,
            JkfKind::Ke => self.ke,
            JkfKind::Gi => self.gi,
            JkfKind::Ki => self.ki,
            JkfKind::Ka => self.ka,
            JkfKind::Hi => self.hi,
            JkfKind::Ou => self.ou,
            JkfKind::To => self.to,
            JkfKind::Ny => self.ny,
            JkfKind::Nk => self.nk,
            JkfKind::Ng => self.ng,
            JkfKind::Um => self.um,
            JkfKind::Ry => self.ry,
        }
    }
}

/// JKF の手番。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize_repr, Deserialize_repr)]
#[repr(u8)]
pub enum JkfColor {
    /// 先手
    Black = 0,
    /// 後手
    White = 1,
}

/// JKF の手の並びの1つの要素。指し手か特殊な指し手と、消費時間・コメント・分岐を持つ。
///
/// 欄の順は、JSON に書く順（消費時間・指し手・特殊な指し手・コメント・分岐）。
///
/// `Clone`・`PartialEq`・`Debug` は、分岐の入れ子の深さで再帰しない。結果は derive したものと同じ（`Debug` は、幅などの書式の指定の無い `{:?}` と `{:#?}` で同じ）。
/// 片付けは入れ子の1段ごとに再帰するので、深い分岐の要素は [`Jkf`] に入れて片付ける。
/// `Serialize`・`Deserialize` は入れ子の1段ごとに再帰する。深い分岐の文字列は [`import_jkf_string`]・[`export_jkf_string`] で読み書きする。
#[derive(Default, Serialize, Deserialize)]
pub struct JkfMoveWithForksAndInfo {
    /// 消費時間。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<JkfConsumption>,
    /// 指し手。JKF の `move`。
    #[serde(rename = "move", default, skip_serializing_if = "Option::is_none")]
    pub recorded_move: Option<JkfMove>,
    /// 特殊な指し手。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub special: Option<JkfSpecial>,
    /// コメント。1行が1要素。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comments: Option<Vec<String>>,
    /// この手の代わりの手順。`forks[k][0]` がこの手の代わりの手（R-JKF-004）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forks: Option<JkfForks>,
}

/// JKF の特殊な指し手の語。
///
/// 15 語に、2つを足した。`Fuujite` は名前だけの特殊な指し手「封じ手」を書く語で、JKF の標準の語ではない。
/// `Other` はほかの全部の語で、その語を名前にした名前だけの特殊な指し手として読む。ただし `Other` の
/// `FUSENSHO`・`FUSENPAI` は不戦勝・不戦敗として読む（JKF の標準の語ではない）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum JkfSpecial {
    /// 投了
    Toryo,
    /// 中断
    Chudan,
    /// 千日手
    Sennichite,
    /// 切れ負け
    TimeUp,
    /// 反則負け
    IllegalMove,
    /// 先手の反則（`+ILLEGAL_ACTION`）
    BlackIllegalAction,
    /// 後手の反則（`-ILLEGAL_ACTION`）
    WhiteIllegalAction,
    /// 持将棋
    Jishogi,
    /// 入玉の勝ちの宣言
    Kachi,
    /// 引き分け
    Hikiwake,
    /// 最大手数
    MaxMoves,
    /// 待った
    Matta,
    /// 詰み
    Tsumi,
    /// 不詰
    Fuzumi,
    /// エラー
    Error,
    /// 封じ手（`FUUJITE`）。JKF の標準の語ではない
    Fuujite,
    /// ほかの語。上の語のどれでもない
    Other(String),
}

impl JkfSpecial {
    /// JKF の語 `name` の特殊な指し手。上の語のどれでもなければ [`JkfSpecial::Other`]。
    pub fn from_name(name: &str) -> Self {
        match name {
            "TORYO" => Self::Toryo,
            "CHUDAN" => Self::Chudan,
            "SENNICHITE" => Self::Sennichite,
            "TIME_UP" => Self::TimeUp,
            "ILLEGAL_MOVE" => Self::IllegalMove,
            "+ILLEGAL_ACTION" => Self::BlackIllegalAction,
            "-ILLEGAL_ACTION" => Self::WhiteIllegalAction,
            "JISHOGI" => Self::Jishogi,
            "KACHI" => Self::Kachi,
            "HIKIWAKE" => Self::Hikiwake,
            "MAX_MOVES" => Self::MaxMoves,
            "MATTA" => Self::Matta,
            "TSUMI" => Self::Tsumi,
            "FUZUMI" => Self::Fuzumi,
            "ERROR" => Self::Error,
            "FUUJITE" => Self::Fuujite,
            _ => Self::Other(name.to_owned()),
        }
    }

    /// JKF の語。
    pub fn name(&self) -> &str {
        match self {
            Self::Toryo => "TORYO",
            Self::Chudan => "CHUDAN",
            Self::Sennichite => "SENNICHITE",
            Self::TimeUp => "TIME_UP",
            Self::IllegalMove => "ILLEGAL_MOVE",
            Self::BlackIllegalAction => "+ILLEGAL_ACTION",
            Self::WhiteIllegalAction => "-ILLEGAL_ACTION",
            Self::Jishogi => "JISHOGI",
            Self::Kachi => "KACHI",
            Self::Hikiwake => "HIKIWAKE",
            Self::MaxMoves => "MAX_MOVES",
            Self::Matta => "MATTA",
            Self::Tsumi => "TSUMI",
            Self::Fuzumi => "FUZUMI",
            Self::Error => "ERROR",
            Self::Fuujite => "FUUJITE",
            Self::Other(name) => name,
        }
    }
}

impl Serialize for JkfSpecial {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for JkfSpecial {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        Ok(Self::from_name(&name))
    }
}

/// 分岐の並び。
pub type JkfForks = Vec<JkfFork>;

/// 1つの分岐の手順。
pub type JkfFork = Vec<JkfMoveWithForksAndInfo>;

/// JKF の消費時間。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct JkfConsumption {
    /// この手の消費時間。
    pub now: JkfTime,
    /// この手までの、同じ手番の側の合計。
    pub total: JkfTime,
}

/// JKF の指し手。
///
/// 欄の順は、JSON に書く順。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JkfMove {
    /// 手番。
    pub color: JkfColor,
    /// 動かす駒（成る前）。
    pub piece: JkfKind,
    /// 移動先。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<JkfPlaceFormat>,
    /// 移動元。打つ手は `None`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<JkfPlaceFormat>,
    /// 直前の手と同じ升へ動くなら真（「同」）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same: Option<bool>,
    /// 成るなら真。成れるのに成らないなら偽。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promote: Option<bool>,
    /// 取る駒。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capture: Option<JkfKind>,
    /// 相対表記。`L`・`C`・`R`・`U`・`M`・`D`・`H` を繋いだもの。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relative: Option<String>,
}

/// JKF の時間。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct JkfTime {
    /// 時。
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "serialize_optional_js_number"
    )]
    pub h: Option<f64>,
    /// 分。
    #[serde(serialize_with = "serialize_js_number")]
    pub m: f64,
    /// 秒。
    #[serde(serialize_with = "serialize_js_number")]
    pub s: f64,
}

/// JS の `JSON.stringify` と同じく、整数の値は小数点を付けずに書き、有限でない数は `null` と書く。
fn serialize_js_number<S: Serializer>(number: &f64, serializer: S) -> Result<S::Ok, S::Error> {
    let number = *number;
    if !number.is_finite() {
        serializer.serialize_none()
    } else if number.fract() == 0.0 && number.abs() < 1e21 {
        // 1e21 より小さい整数は i128 に収まり、JS も指数を使わずに書く。-0 は 0 になる。
        serializer.serialize_i128(number as i128)
    } else {
        serializer.serialize_f64(number)
    }
}

fn serialize_optional_js_number<S: Serializer>(
    number: &Option<f64>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match number {
        Some(number) => serialize_js_number(number, serializer),
        None => serializer.serialize_none(),
    }
}

/// JKF の升の座標。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct JkfPlaceFormat {
    /// 筋。
    pub x: i32,
    /// 段。
    pub y: i32,
}

/// JKF の駒の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[allow(missing_docs)]
pub enum JkfKind {
    #[serde(rename = "FU")]
    Fu,
    #[serde(rename = "KY")]
    Ky,
    #[serde(rename = "KE")]
    Ke,
    #[serde(rename = "GI")]
    Gi,
    #[serde(rename = "KI")]
    Ki,
    #[serde(rename = "KA")]
    Ka,
    #[serde(rename = "HI")]
    Hi,
    #[serde(rename = "OU")]
    Ou,
    #[serde(rename = "TO")]
    To,
    #[serde(rename = "NY")]
    Ny,
    #[serde(rename = "NK")]
    Nk,
    #[serde(rename = "NG")]
    Ng,
    #[serde(rename = "UM")]
    Um,
    #[serde(rename = "RY")]
    Ry,
}

const JKF_KINDS: [JkfKind; 14] = [
    JkfKind::Fu,
    JkfKind::Ky,
    JkfKind::Ke,
    JkfKind::Gi,
    JkfKind::Ki,
    JkfKind::Ka,
    JkfKind::Hi,
    JkfKind::Ou,
    JkfKind::To,
    JkfKind::Ny,
    JkfKind::Nk,
    JkfKind::Ng,
    JkfKind::Um,
    JkfKind::Ry,
];

const fn piece_type_of(kind: JkfKind) -> PieceType {
    match kind {
        JkfKind::Fu => PieceType::Pawn,
        JkfKind::Ky => PieceType::Lance,
        JkfKind::Ke => PieceType::Knight,
        JkfKind::Gi => PieceType::Silver,
        JkfKind::Ki => PieceType::Gold,
        JkfKind::Ka => PieceType::Bishop,
        JkfKind::Hi => PieceType::Rook,
        JkfKind::Ou => PieceType::King,
        JkfKind::To => PieceType::PromPawn,
        JkfKind::Ny => PieceType::PromLance,
        JkfKind::Nk => PieceType::PromKnight,
        JkfKind::Ng => PieceType::PromSilver,
        JkfKind::Um => PieceType::Horse,
        JkfKind::Ry => PieceType::Dragon,
    }
}

const fn kind_of(piece_type: PieceType) -> JkfKind {
    match piece_type {
        PieceType::Pawn => JkfKind::Fu,
        PieceType::Lance => JkfKind::Ky,
        PieceType::Knight => JkfKind::Ke,
        PieceType::Silver => JkfKind::Gi,
        PieceType::Gold => JkfKind::Ki,
        PieceType::Bishop => JkfKind::Ka,
        PieceType::Rook => JkfKind::Hi,
        PieceType::King => JkfKind::Ou,
        PieceType::PromPawn => JkfKind::To,
        PieceType::PromLance => JkfKind::Ny,
        PieceType::PromKnight => JkfKind::Nk,
        PieceType::PromSilver => JkfKind::Ng,
        PieceType::Horse => JkfKind::Um,
        PieceType::Dragon => JkfKind::Ry,
    }
}

const fn color_of(color: Option<JkfColor>) -> Color {
    match color {
        Some(JkfColor::White) => Color::White,
        Some(JkfColor::Black) | None => Color::Black,
    }
}

const fn jkf_color_of(color: Color) -> JkfColor {
    match color {
        Color::Black => JkfColor::Black,
        Color::White => JkfColor::White,
    }
}

/// 名前の付いた開始局面と JKF の手合割の名前。書くときは、この並びの順に局面を比べる。
const PRESETS: [(&str, &str); 11] = [
    ("HIRATE", InitialPositionSfen::STANDARD),
    ("KY", InitialPositionSfen::HANDICAP_LANCE),
    ("KY_R", InitialPositionSfen::HANDICAP_RIGHT_LANCE),
    ("KA", InitialPositionSfen::HANDICAP_BISHOP),
    ("HI", InitialPositionSfen::HANDICAP_ROOK),
    ("HIKY", InitialPositionSfen::HANDICAP_ROOK_LANCE),
    ("2", InitialPositionSfen::HANDICAP_2PIECES),
    ("4", InitialPositionSfen::HANDICAP_4PIECES),
    ("6", InitialPositionSfen::HANDICAP_6PIECES),
    ("8", InitialPositionSfen::HANDICAP_8PIECES),
    ("10", InitialPositionSfen::HANDICAP_10PIECES),
];

/// [`InitialPositionSfen`] に定数の無い手合割の名前と、KIF の手合割の名前。開始局面は KIF の読み手の表で引く（R-HC-003）。
const PRESETS_READ_AS_KIF_HANDICAPS: [(&str, &str); 5] = [
    ("3", "三枚落ち"),
    ("5", "五枚落ち"),
    ("5_L", "左五枚落ち"),
    ("7_L", "左七枚落ち"),
    ("7_R", "右七枚落ち"),
];

/// 記録された手は確認せずに指す（R-RULE-002）。
const FORCED: DoMoveOption = DoMoveOption {
    ignore_validation: true,
};

/// 名前だけの特殊な指し手「封じ手」の名前。JKF には `FUUJITE` と書く。
const SEALED_MOVE_NAME: &str = "封じ手";

/// CSA に語の無い決まった特殊な指し手と、JKF に書く語。JKF の標準の語ではないが、obs-shogi が保存した JKF にある。
const DEFAULT_RESULT_NAMES: [(SpecialMoveType, &str); 2] = [
    (SpecialMoveType::WinByDefault, "FUSENSHO"),
    (SpecialMoveType::LoseByDefault, "FUSENPAI"),
];

/// JKF を読めなかった理由。
#[derive(Debug, Clone, PartialEq)]
pub enum InvalidJkfError {
    /// 文字列が JSON でないか、JKF の型に合わない。serde_json の理由を持つ。
    Json(String),
    /// 知らない手合割の名前。
    UnsupportedPreset(String),
    /// 盤の筋の配列が 9 個ない。
    IncompleteBoard,
    /// 移動元の無い手に、打つ（`H`）でない相対表記がある。
    UnnormalizedMove(JkfMove),
    /// 移動先の無い手か、移動元に駒の無い手。
    InvalidMove(JkfMove),
}

impl fmt::Display for InvalidJkfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(reason) => write!(f, "failed to parse JSON: {reason}"),
            Self::UnsupportedPreset(preset) => {
                write!(f, "initial position preset not supported: {preset}")
            }
            Self::IncompleteBoard => f.write_str("initial board must have 9 files"),
            Self::UnnormalizedMove(_) => f.write_str("unnormalized-JKF not supported."),
            Self::InvalidMove(invalid) => {
                write!(
                    f,
                    "invalid move: {}",
                    serde_json::to_string(invalid).unwrap_or_default()
                )
            }
        }
    }
}

impl Error for InvalidJkfError {}

/// JKF の文字列 `data` を読み、棋譜の木にする。読めなければ理由を返す（[`import_jkf`]）。
///
/// 分岐の入れ子の深さに上限は無い。
pub fn import_jkf_string(data: &str) -> Result<Record, InvalidJkfError> {
    import_jkf(&json::parse_jkf(data)?)
}

/// JKF `jkf` を読み、棋譜の木にする。
///
/// 指し手は確認せずに指す（反則手が記録された棋譜も読む）。読むのは、手の移動元・移動先・成ると、特殊な指し手・消費時間の `now`・
/// コメント・分岐。手番・駒・取る駒・`same`・`relative`・消費時間の `total` は、局面から決まるので読まない。
/// 知らない手合割、9 筋に足りない盤、移動元に駒の無い手は読めない。
pub fn import_jkf(jkf: &Jkf) -> Result<Record, InvalidJkfError> {
    let mut record = Record::new(initial_position_of(jkf.initial.as_ref())?);
    record.set_metadata(metadata_of(&jkf.header));

    // 分岐を積んで後から読む。積んだ分岐は、読み終えた手からルートの方へ戻ったノードの次に足す。
    // 分岐を積んだときのノードとその局面も積み、戻ったノードがそれなら、ルートから指し直さずにその局面を使う。
    let mut current = record.first().id();
    let mut position = record.initial_position().clone();
    let mut pending = vec![PendingFork {
        base_ply: 0,
        pushed_at: None,
        entries: &jkf.moves,
    }];
    while let Some(fork) = pending.pop() {
        let base = ancestor_at(&record, current, fork.base_ply);
        if base != current {
            current = base;
            position = match fork.pushed_at {
                Some((pushed, pushed_position)) if pushed == base => pushed_position,
                _ => node(&record, current).position(),
            };
        }
        for entry in fork.entries {
            let ply = node(&record, current).ply();
            let entry_start = entry.forks.as_ref().map(|_| (current, position.clone()));
            if let Some(recorded_move) = &entry.recorded_move {
                let played = move_of(&record, current, &position, recorded_move)?;
                // 指せない手は足さず、続く消費時間とコメントは今のノードに付ける。
                if let Some(appended) = record.append_after(current, played, FORCED) {
                    current = appended;
                    position.do_move(played, FORCED);
                }
            }
            // 空の語は、特殊な指し手が無いものとして読む。
            if let Some(special) = entry
                .special
                .as_ref()
                .filter(|special| !special.name().is_empty())
            {
                let next_color = node(&record, current).next_color();
                let special = special_move_of(special, next_color);
                if let Some(appended) =
                    record.append_after(current, special, DoMoveOption::default())
                {
                    current = appended;
                }
            }
            if let Some(time) = &entry.time {
                if let Some(mut written) = record.node_mut(current) {
                    written.set_elapsed_ms(elapsed_ms_of(&time.now));
                }
            }
            if let Some(comments) = &entry.comments {
                if let Some(mut written) = record.node_mut(current) {
                    written.set_comment(comments.join("\n"));
                }
            }
            if let Some(forks) = &entry.forks {
                pending.extend(forks.iter().rev().map(|fork| PendingFork {
                    base_ply: ply,
                    pushed_at: entry_start.clone(),
                    entries: fork,
                }));
            }
        }
    }
    Ok(record)
}

/// 後から読む分岐の手順。
struct PendingFork<'a> {
    /// 分岐の1つ目の手を指す前の手数。
    base_ply: usize,
    /// 分岐を積んだ要素を読み始めたときのノードとその局面。
    pushed_at: Option<(NodeId, Position)>,
    entries: &'a [JkfMoveWithForksAndInfo],
}

// `current` は、足したノードか、その祖先か、木を組む間に読んだノードなので、必ずこの版にある。
fn node(record: &Record, id: NodeId) -> Node<'_> {
    record.node(id).unwrap_or_else(|| record.first())
}

/// `id` からルートの方へ戻り、手数 `ply` のノードを返す。`ply` が `id` の手数より大きければ `id` のまま。
fn ancestor_at(record: &Record, id: NodeId, ply: usize) -> NodeId {
    let mut at = node(record, id);
    while at.ply() > ply {
        match at.prev() {
            Some(prev) => at = prev,
            None => break,
        }
    }
    at.id()
}

/// JKF の手合割の名前 `preset`（`initial.preset` の `"HIRATE"`・`"KY"`・`"5_L"` など）の開始局面の SFEN。
/// JKF の読み手が読める名前の全部を引く。局面を `data` に書く `"OTHER"` と、知らない名前は `None`。
pub fn jkf_preset_to_sfen(preset: &str) -> Option<&'static str> {
    if let Some((_, sfen)) = PRESETS.iter().find(|(name, _)| *name == preset) {
        return Some(sfen);
    }
    PRESETS_READ_AS_KIF_HANDICAPS
        .iter()
        .find(|(name, _)| *name == preset)
        .and_then(|(_, kif_name)| handicap_sfen(kif_name))
}

fn initial_position_of(initial: Option<&JkfInitial>) -> Result<Position, InvalidJkfError> {
    let Some(initial) = initial else {
        return Ok(Position::new());
    };
    if let Some(sfen) = jkf_preset_to_sfen(&initial.preset) {
        return Ok(Position::from_sfen(sfen).unwrap_or_default());
    }
    if initial.preset != "OTHER" {
        return Err(InvalidJkfError::UnsupportedPreset(initial.preset.clone()));
    }
    let mut board = Board::new();
    board.clear();
    let Some(data) = &initial.data else {
        return Ok(Position::from_parts(
            board,
            Color::Black,
            Hand::new(),
            Hand::new(),
        ));
    };
    if let JkfBoard::Squares(files) = &data.board {
        if files.len() < 9 {
            return Err(InvalidJkfError::IncompleteBoard);
        }
        for (file, squares) in (1..=9).zip(files) {
            for (rank, square) in (1..=9).zip(squares) {
                if let Some(kind) = square.kind {
                    let piece = Piece::new(color_of(square.color), piece_type_of(kind));
                    board.set(Square::new(file, rank), piece);
                }
            }
        }
    }
    let [black, white] = &data.hands;
    Ok(Position::from_parts(
        board,
        color_of(Some(data.color)),
        hand_of(black),
        hand_of(white),
    ))
}

/// 持ち駒。玉と成った駒の枚数は持たない（局面はそれらの枚数を常に 0 にする）。
fn hand_of(hand: &JkfHand) -> Hand {
    let mut held = Hand::new();
    for kind in JKF_KINDS {
        let piece_type = piece_type_of(kind);
        if HAND_PIECE_TYPES.contains(&piece_type) {
            held.set(piece_type, hand.count(kind).unwrap_or(0));
        }
    }
    held
}

fn metadata_of(header: &JkfHeader) -> RecordMetadata {
    let mut metadata = RecordMetadata::new();
    for (key, value) in header.iter() {
        match kakinoki_to_metadata_key(key) {
            Some(standard) => metadata.set_standard_metadata(standard, value),
            None => metadata.set_custom_metadata(key, value),
        }
    }
    metadata
}

/// ノード `current` とその局面 `position` で、JKF の指し手 `recorded_move` を作る。
fn move_of(
    record: &Record,
    current: NodeId,
    position: &Position,
    recorded_move: &JkfMove,
) -> Result<Move, InvalidJkfError> {
    let at = node(record, current);
    let from = match (recorded_move.from, recorded_move.relative.as_deref()) {
        (Some(from), _) => MoveFrom::Square(Square::new(from.x, from.y)),
        (None, Some(relative)) if !relative.is_empty() && relative != "H" => {
            return Err(InvalidJkfError::UnnormalizedMove(recorded_move.clone()))
        }
        (None, _) => MoveFrom::Drop(piece_type_of(recorded_move.piece)),
    };
    // 移動先の無い「同」の手は、今のノードの1つ前のノードの手の移動先へ動かす。
    let to = match (recorded_move.to, recorded_move.same) {
        (Some(to), _) => Some(Square::new(to.x, to.y)),
        (None, Some(true)) => at.prev().and_then(|prev| match prev.recorded_move() {
            MoveOrSpecialMove::Move(played) => Some(played.to()),
            MoveOrSpecialMove::Special(_) => None,
        }),
        (None, _) => None,
    };
    let invalid = || InvalidJkfError::InvalidMove(recorded_move.clone());
    let to = to.ok_or_else(invalid)?;
    let created = position.create_move(from, to).ok_or_else(invalid)?;
    Ok(if recorded_move.promote == Some(true) {
        created.with_promote()
    } else {
        created
    })
}

/// JKF の特殊な指し手の語を、手番 `next_color` の特殊な指し手にする。`FUUJITE` は「封じ手」に、
/// `FUSENSHO`・`FUSENPAI` は不戦勝・不戦敗にする。
fn special_move_of(special: &JkfSpecial, next_color: Color) -> SpecialMove {
    if let Some((kind, _)) = DEFAULT_RESULT_NAMES
        .iter()
        .find(|(_, name)| *name == special.name())
    {
        return special_move(*kind).into();
    }
    match special {
        JkfSpecial::Fuujite => any_special_move(SEALED_MOVE_NAME).into(),
        _ => special_move_by_name(special.name(), next_color),
    }
}

/// JKF の時間をミリ秒にする。浮動小数の結果が変わらないよう、時・分・秒を決まった順に `f64` で計算する。
fn elapsed_ms_of(time: &JkfTime) -> f64 {
    let hours = time
        .h
        .filter(|hours| *hours != 0.0 && !hours.is_nan())
        .unwrap_or(0.0);
    (hours * 60.0 * 60.0 + time.m * 60.0 + time.s) * 1000.0
}

/// JKF の文字列。JS の `JSON.stringify` と同じく、空白を入れずに書く（[`export_jkf`]）。
pub fn export_jkf_string(record: &Record) -> String {
    // 文字列のキーと値だけを持ち、有限でない数は null と書くので、書くのに失敗しない。
    json::jkf_to_string(&export_jkf(record)).unwrap_or_default()
}

/// 棋譜の木 `record` を JKF にする。
///
/// 次は書かない。開始局面のノードの消費時間、しおり、利用者のデータ、秒より細かい消費時間、
/// トライとその後ろ（分岐とコメント）。
/// 不戦勝・不戦敗は `FUSENSHO`・`FUSENPAI`、名前だけの特殊な指し手はその名前（「封じ手」は `FUUJITE`）で書き、
/// 後ろも書く。`FUSENSHO`・`FUSENPAI`・`FUUJITE` は JKF の標準の語ではない。
/// 名前が空の特殊な指し手は、そのノードとその後ろを書かず、兄弟の手は書く。
/// 直前の手と同じ升へ動く手には、必ず `same` を書く。
pub fn export_jkf(record: &Record) -> Jkf {
    let first = record.first();
    let mut builder = Builder::new();
    builder.enter(JkfMoveWithForksAndInfo {
        comments: comments_of(first.comment()),
        ..Default::default()
    });
    builder.leave();
    build_lines(
        &mut builder,
        written_children_of(first),
        record.initial_position(),
        &mut ElapsedTotals::new(record),
    );
    Jkf {
        header: header_of(record.metadata()),
        initial: Some(initial_of(record.initial_position())),
        moves: builder.finish(),
    }
}

fn header_of(metadata: &RecordMetadata) -> JkfHeader {
    let mut header = JkfHeader::new();
    for key in metadata.standard_metadata_keys() {
        if let Some(value) = metadata.standard_metadata(key) {
            header.insert(metadata_key_to_kakinoki(key), value);
        }
    }
    for key in metadata.custom_metadata_keys() {
        if let Some(value) = metadata.custom_metadata(key) {
            header.insert(key, value);
        }
    }
    header
}

fn initial_of(position: &Position) -> JkfInitial {
    let sfen = position.sfen();
    let preset = PRESETS
        .iter()
        .find(|(_, preset_sfen)| *preset_sfen == sfen)
        .map(|(preset, _)| *preset)
        .or_else(|| {
            let kif_name = handicap_name(&sfen)?;
            PRESETS_READ_AS_KIF_HANDICAPS
                .iter()
                .find(|(_, name)| *name == kif_name)
                .map(|(preset, _)| *preset)
        });
    if let Some(preset) = preset {
        return JkfInitial {
            preset: preset.to_owned(),
            data: None,
        };
    }
    let squares = (1..=9)
        .map(|file| {
            (1..=9)
                .map(|rank| match position.board().at(Square::new(file, rank)) {
                    Some(piece) => JkfSquare {
                        color: Some(jkf_color_of(piece.color())),
                        kind: Some(kind_of(piece.kind())),
                    },
                    None => JkfSquare::default(),
                })
                .collect()
        })
        .collect();
    JkfInitial {
        preset: "OTHER".to_owned(),
        data: Some(JkfInitialData {
            color: jkf_color_of(position.color()),
            board: JkfBoard::Squares(squares),
            hands: [
                jkf_hand_of(position.black_hand()),
                jkf_hand_of(position.white_hand()),
            ],
        }),
    }
}

fn jkf_hand_of(hand: &Hand) -> JkfHand {
    JkfHand {
        fu: Some(hand.count(PieceType::Pawn)),
        ky: Some(hand.count(PieceType::Lance)),
        ke: Some(hand.count(PieceType::Knight)),
        gi: Some(hand.count(PieceType::Silver)),
        ki: Some(hand.count(PieceType::Gold)),
        ka: Some(hand.count(PieceType::Bishop)),
        hi: Some(hand.count(PieceType::Rook)),
        ..Default::default()
    }
}

/// コメントを行に分ける。末尾の JS の空白（[`trim_end_js`]）を落としてから `\n` で分ける。
fn comments_of(comment: &str) -> Option<Vec<String>> {
    if comment.is_empty() {
        return None;
    }
    Some(
        trim_end_js(comment)
            .split('\n')
            .map(str::to_owned)
            .collect(),
    )
}

/// JS の `String.prototype.trimEnd` と同じく、末尾の空白と改行を落とす。
///
/// JS の空白は Rust の `char::is_whitespace` と2文字違う。JS は BOM（U+FEFF）を空白とし、U+0085 を空白としない。
fn trim_end_js(text: &str) -> &str {
    text.trim_end_matches(|c: char| match c {
        '\u{feff}' => true,
        '\u{85}' => false,
        _ => c.is_whitespace(),
    })
}

/// 書いている途中の1本の手順。
struct LineFrame<'a> {
    /// 今の手を指す前の局面。
    position: Position,
    /// 今の手。`None` なら手順を書き終えた。
    at: Option<Node<'a>>,
    /// 今の手の兄弟のうち、まだ分岐に書いていない手。
    alternatives: std::vec::IntoIter<Node<'a>>,
    /// 今の手の要素を書き始めて、まだ終えていなければ真。
    entered: bool,
}

impl<'a> LineFrame<'a> {
    fn new(siblings: Vec<Node<'a>>, position: Position) -> Self {
        let mut siblings = siblings.into_iter();
        Self {
            position,
            at: siblings.next(),
            alternatives: siblings,
            entered: false,
        }
    }
}

/// 兄弟の手 `siblings` の1つ目から始まる手順を、手を指す前の局面 `before` から `builder` の今の並びに書く。2つ目からは、
/// 1つ目の分岐に書く。分岐の入れ子は `stack` に積み、再帰しない。
fn build_lines(
    builder: &mut Builder,
    siblings: Vec<Node<'_>>,
    before: &Position,
    totals: &mut ElapsedTotals<'_>,
) {
    let mut stack = vec![LineFrame::new(siblings, before.clone())];
    while let Some(line) = stack.last_mut() {
        let Some(node) = line.at else {
            stack.pop();
            if !stack.is_empty() {
                builder.leave_fork();
            }
            continue;
        };
        if !line.entered {
            let total = totals.total_elapsed_ms(node);
            let Some(entry) = entry_of(node, &line.position, total) else {
                // JKF に語の無い決まった特殊な指し手（開始・トライ）は、そこで書くのをやめる。
                line.at = None;
                continue;
            };
            builder.enter(entry);
            line.entered = true;
            if !line.alternatives.as_slice().is_empty() {
                builder.begin_forks();
            }
        }
        if let Some(alternative) = line.alternatives.next() {
            builder.enter_fork();
            let position = line.position.clone();
            stack.push(LineFrame::new(vec![alternative], position));
            continue;
        }
        builder.leave();
        line.entered = false;
        if let MoveOrSpecialMove::Move(played) = node.recorded_move() {
            if !line.position.do_move(*played, FORCED) {
                line.at = None;
                continue;
            }
        }
        let mut children = written_children_of(node).into_iter();
        line.at = children.next();
        line.alternatives = children.collect::<Vec<_>>().into_iter();
    }
}

/// ノード `node` の要素。分岐は持たない。手を指す前の局面は `before`、消費時間の合計は `total`（[`Node::total_elapsed_ms`]）。
/// JKF に語の無い決まった特殊な指し手（開始・トライ）は `None`。
fn entry_of(node: Node<'_>, before: &Position, total: f64) -> Option<JkfMoveWithForksAndInfo> {
    let mut entry = JkfMoveWithForksAndInfo {
        time: Some(JkfConsumption {
            now: minutes_and_seconds_of(node.elapsed_ms()),
            total: hours_minutes_and_seconds_of(total),
        }),
        ..Default::default()
    };
    match node.recorded_move() {
        MoveOrSpecialMove::Move(played) => {
            entry.recorded_move = Some(jkf_move_of(*played, node, before));
        }
        MoveOrSpecialMove::Special(special) => {
            entry.special = Some(special_name_of(special, node.next_color())?);
        }
    }
    entry.comments = comments_of(node.comment());
    Some(entry)
}

/// `parent` の子のうち JKF に書くもの。名前が空の特殊な指し手を除く。空の語は読み手が特殊な指し手と
/// 読まないので、書くとそのコメントと時間が1つ前の手に付く。
fn written_children_of(parent: Node<'_>) -> Vec<Node<'_>> {
    std::iter::successors(parent.next(), Node::branch)
        .filter(|child| !is_special_move_with_an_empty_name(child.recorded_move()))
        .collect()
}

fn is_special_move_with_an_empty_name(recorded: &MoveOrSpecialMove) -> bool {
    matches!(recorded, MoveOrSpecialMove::Special(SpecialMove::Any(any)) if any.name().is_empty())
}

/// 特殊な指し手の JKF の語。決まった特殊な指し手は CSA の語で、不戦勝・不戦敗は `FUSENSHO`・`FUSENPAI`、
/// ほかに語が無ければ `None`。名前だけの特殊な指し手はその名前で、「封じ手」は `FUUJITE`。
fn special_name_of(special: &SpecialMove, next_color: Color) -> Option<JkfSpecial> {
    match special {
        SpecialMove::Any(any) if any.name() == SEALED_MOVE_NAME => Some(JkfSpecial::Fuujite),
        SpecialMove::Any(any) => Some(JkfSpecial::from_name(any.name())),
        SpecialMove::Predefined(predefined) => csa_special_move_name(special, next_color)
            .or_else(|| {
                DEFAULT_RESULT_NAMES
                    .iter()
                    .find(|(kind, _)| *kind == predefined.kind())
                    .map(|(_, name)| *name)
            })
            .map(JkfSpecial::from_name),
    }
}

fn jkf_move_of(played: Move, node: Node<'_>, before: &Position) -> JkfMove {
    let mut written = JkfMove {
        color: jkf_color_of(played.color()),
        piece: kind_of(played.piece_type()),
        to: Some(place_of(played.to())),
        from: None,
        same: None,
        promote: None,
        capture: None,
        relative: None,
    };
    if let MoveFrom::Square(from) = played.from() {
        written.from = Some(place_of(from));
        // 升の値で比べる。どの形式から読んだ棋譜でも、同じ木なら同じ JKF になる。
        let previous_to = node.prev().and_then(|prev| match prev.recorded_move() {
            MoveOrSpecialMove::Move(previous) => Some(previous.to()),
            MoveOrSpecialMove::Special(_) => None,
        });
        if previous_to == Some(played.to()) {
            written.same = Some(true);
        }
        if played.promote() {
            written.promote = Some(true);
        } else if is_promotable(played.piece_type())
            && (is_promotable_rank(played.color(), from.rank())
                || is_promotable_rank(played.color(), played.to().rank()))
        {
            written.promote = Some(false);
        }
        written.capture = played.captured_piece_type().map(kind_of);
    }
    let relative: String = direction_modifier(played, before)
        .chars()
        .filter_map(|modifier| match modifier {
            '左' => Some('L'),
            '直' => Some('C'),
            '右' => Some('R'),
            '上' => Some('U'),
            '寄' => Some('M'),
            '引' => Some('D'),
            '打' => Some('H'),
            _ => None,
        })
        .collect();
    if !relative.is_empty() {
        written.relative = Some(relative);
    }
    written
}

const fn place_of(square: Square) -> JkfPlaceFormat {
    JkfPlaceFormat {
        x: square.file(),
        y: square.rank(),
    }
}

fn minutes_and_seconds_of(ms: f64) -> JkfTime {
    JkfTime {
        h: None,
        m: (ms / 60_000.0).floor(),
        s: (ms / 1000.0).floor() % 60.0,
    }
}

fn hours_minutes_and_seconds_of(ms: f64) -> JkfTime {
    JkfTime {
        h: Some((ms / 3_600_000.0).floor()),
        m: (ms / 60_000.0).floor() % 60.0,
        s: (ms / 1000.0).floor() % 60.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn play(record: &mut Record, node: NodeId, usi_move: &str) -> NodeId {
        let position = record.node(node).unwrap().position();
        let played = position.create_move_by_usi(usi_move).unwrap();
        record
            .append_after(node, played, DoMoveOption::default())
            .unwrap()
    }

    fn special(record: &mut Record, node: NodeId, name: &str) -> NodeId {
        let any: SpecialMove = any_special_move(name).into();
        record
            .append_after(node, any, DoMoveOption::default())
            .unwrap()
    }

    #[test]
    fn a_sealed_move_is_written_as_fuujite_with_its_comment_and_forks() {
        let mut record = Record::new(Position::new());
        let first = record.first().id();
        let opening = play(&mut record, first, "7g7f");
        let sealed = special(&mut record, opening, SEALED_MOVE_NAME);
        record
            .node_mut(sealed)
            .unwrap()
            .set_comment("封じた".to_owned());
        play(&mut record, opening, "3c3d");

        let written = serde_json::to_value(export_jkf(&record)).unwrap();
        let entry = &written["moves"][2];
        assert_eq!(entry["special"], "FUUJITE");
        assert_eq!(entry["comments"], json!(["封じた"]));
        assert_eq!(
            entry["forks"][0][0]["move"]["to"],
            json!({ "x": 3, "y": 4 })
        );
    }

    #[test]
    fn a_special_move_with_only_a_name_is_written_under_that_name() {
        let mut record = Record::new(Position::new());
        let first = record.first().id();
        special(&mut record, first, "持将棋の宣言");
        let written = serde_json::to_value(export_jkf(&record)).unwrap();
        assert_eq!(written["moves"][1]["special"], "持将棋の宣言");
    }

    // KI2 の `まで` だけの行は、名前が空の特殊な指し手になる。JKF の読み手は空の語を特殊な指し手と
    // 読まないので、書くとその手のコメントと時間が1つ前の手に付く。
    #[test]
    fn the_comment_after_a_bare_ki2_end_of_game_line_does_not_move_to_the_previous_move() {
        let mut read =
            crate::kakinoki::import_ki2("▲７六歩\n*７六歩のコメント\nまで1手で\n*終局のコメント")
                .unwrap()
                .record;
        let opening = read.first().next().unwrap().id();
        read.node_mut(opening).unwrap().set_elapsed_ms(3000.0);
        let ended = read.node(opening).unwrap().next().unwrap().id();
        assert_eq!(
            read.node(ended).unwrap().recorded_move(),
            &MoveOrSpecialMove::Special(any_special_move("").into())
        );
        read.node_mut(ended).unwrap().set_elapsed_ms(5000.0);

        let back = import_jkf_string(&export_jkf_string(&read)).unwrap();
        let opening = back.first().next().unwrap();
        assert_eq!(opening.comment(), "７六歩のコメント");
        assert_eq!(opening.elapsed_ms(), 3000.0);
        assert!(opening.next().is_none());
    }

    #[test]
    fn the_siblings_of_a_special_move_with_an_empty_name_are_written() {
        let ki2 = "▲７六歩\nまで1手で\n*終局のコメント\n\n変化：2手\n△３四歩\n*３四歩のコメント";
        let read = crate::kakinoki::import_ki2(ki2).unwrap().record;
        let written = serde_json::to_value(export_jkf(&read)).unwrap();
        let moves = written["moves"].as_array().unwrap();
        assert_eq!(moves.len(), 3);
        assert_eq!(moves[2]["move"]["to"], json!({ "x": 3, "y": 4 }));
        assert_eq!(moves[2]["comments"], json!(["３四歩のコメント"]));
        assert!(moves[2].get("forks").is_none());

        let mut record = Record::new(Position::new());
        let first = record.first().id();
        let opening = play(&mut record, first, "7g7f");
        play(&mut record, opening, "3c3d");
        special(&mut record, opening, "");
        let written = serde_json::to_value(export_jkf(&record)).unwrap();
        assert!(written["moves"][2].get("forks").is_none());
    }

    // 書いた JKF を読み直して、同じ木に戻すため（要件 4）。
    #[test]
    fn fuujite_is_read_as_the_sealed_move() {
        let record =
            import_jkf_string(r#"{"header":{},"moves":[{},{"special":"FUUJITE"}]}"#).unwrap();
        let read = record.first().next().unwrap();
        assert_eq!(
            read.recorded_move(),
            &MoveOrSpecialMove::Special(any_special_move(SEALED_MOVE_NAME).into())
        );
    }

    // KIF の `同` から読んだ手だけでなく、CSA と JKF から読んだ手や、ここのように手から組んだ木でも書く。
    #[test]
    fn a_move_to_the_square_of_the_previous_move_is_written_as_same() {
        let mut record = Record::new(Position::new());
        let first = record.first().id();
        let mut at = play(&mut record, first, "7g7f");
        at = play(&mut record, at, "3c3d");
        at = play(&mut record, at, "8h2b+");
        play(&mut record, at, "3a2b");

        let written = serde_json::to_value(export_jkf(&record)).unwrap();
        assert_eq!(written["moves"][4]["move"]["same"], true);
        assert_eq!(written["moves"][3]["move"].get("same"), None);
    }

    // 型に合わない値を読める所まで使うと、どこまで読んだかを報告できない（要件 3・4）。
    #[test]
    fn values_outside_the_jkf_types_are_not_read() {
        let invalid = [
            r#"{"header":{"先手":1},"moves":[{}]}"#,
            r#"{"header":{"先手":"a","先手":"b"},"moves":[{}]}"#,
            r#"{"header":{},"moves":[{},{"move":{"color":2,"piece":"FU","to":{"x":7,"y":6},"from":{"x":7,"y":7}}}]}"#,
            r#"{"header":{},"moves":[{},{"move":{"color":0,"to":{"x":7,"y":6},"from":{"x":7,"y":7}}}]}"#,
            r#"{"header":{},"moves":[{},{"move":{"color":0,"piece":"FU","to":{"x":7.5,"y":6},"from":{"x":7,"y":7}}}]}"#,
            r#"{"header":{},"moves":[{},{"time":{"now":{"m":0,"s":1}}}]}"#,
        ];
        for data in invalid {
            assert!(
                matches!(import_jkf_string(data), Err(InvalidJkfError::Json(_))),
                "{data}"
            );
        }
    }

    #[test]
    fn a_reason_is_returned_when_the_jkf_is_not_read() {
        assert!(matches!(
            import_jkf_string(r#"{"header":{},"initial":{"preset":"9"},"moves":[{}]}"#),
            Err(InvalidJkfError::UnsupportedPreset(preset)) if preset == "9"
        ));
        assert!(matches!(
            import_jkf_string("{"),
            Err(InvalidJkfError::Json(_))
        ));
    }

    // R-HC-003: KIF の読み手と同じ開始局面で読み、上手（後手）から指す（R-HC-001）。
    #[test]
    fn the_five_handicaps_without_a_constant_are_read_as_the_kif_reader_reads_them() {
        let cases = [
            ("3", "三枚落ち"),
            ("5", "五枚落ち"),
            ("5_L", "左五枚落ち"),
            ("7_L", "左七枚落ち"),
            ("7_R", "右七枚落ち"),
        ];
        for (preset, kif_name) in cases {
            let jkf = format!(
                r#"{{"header":{{}},"initial":{{"preset":"{preset}"}},"moves":[{{}},{{"move":{{"color":1,"piece":"OU","from":{{"x":5,"y":1}},"to":{{"x":5,"y":2}}}}}}]}}"#
            );
            let read = import_jkf_string(&jkf).unwrap();
            let kif = crate::kakinoki::import_kif(&format!("手合割：{kif_name}\n   1 ５二玉(51)"))
                .unwrap()
                .record;
            assert_eq!(
                read.initial_position().sfen(),
                kif.initial_position().sfen(),
                "{preset}"
            );
            let first = read.first().next().unwrap();
            assert_eq!(
                first.recorded_move(),
                kif.first().next().unwrap().recorded_move(),
                "{preset}"
            );
        }
    }

    // R-HC-005: 読める手合割の名前は、書くときも名前で書く。
    #[test]
    fn the_five_handicaps_read_from_kif_are_written_with_the_preset_word() {
        let cases = [
            ("3", "三枚落ち"),
            ("5", "五枚落ち"),
            ("5_L", "左五枚落ち"),
            ("7_L", "左七枚落ち"),
            ("7_R", "右七枚落ち"),
        ];
        for (preset, kif_name) in cases {
            let kif = crate::kakinoki::import_kif(&format!("手合割：{kif_name}\n   1 ５二玉(51)"))
                .unwrap()
                .record;
            let written = export_jkf(&kif);
            assert_eq!(
                serde_json::to_value(&written.initial).unwrap(),
                json!({"preset": preset}),
                "{preset}"
            );
            let read_back = import_jkf_string(&export_jkf_string(&kif)).unwrap();
            assert_eq!(
                read_back.initial_position().sfen(),
                kif.initial_position().sfen(),
                "{preset}"
            );
        }
    }

    #[test]
    fn jkf_preset_to_sfen_returns_the_initial_position_the_reader_starts_from() {
        let presets = [
            "HIRATE", "KY", "KY_R", "KA", "HI", "HIKY", "2", "3", "4", "5", "5_L", "6", "7_L",
            "7_R", "8", "10",
        ];
        for preset in presets {
            let jkf =
                format!(r#"{{"header":{{}},"initial":{{"preset":"{preset}"}},"moves":[{{}}]}}"#);
            let read = import_jkf_string(&jkf).unwrap();
            assert_eq!(
                jkf_preset_to_sfen(preset),
                Some(read.initial_position().sfen().as_str()),
                "{preset}"
            );
        }
        for not_a_preset in ["OTHER", "9", "hirate", ""] {
            assert_eq!(jkf_preset_to_sfen(not_a_preset), None, "{not_a_preset}");
        }
    }

    #[test]
    fn fusensho_and_fusenpai_are_read_as_win_and_loss_by_default() {
        let options = crate::kakinoki::KifExportOptions::default();
        for (name, kif_name, kind) in [
            ("FUSENSHO", "不戦勝", SpecialMoveType::WinByDefault),
            ("FUSENPAI", "不戦敗", SpecialMoveType::LoseByDefault),
        ] {
            let jkf = format!(r#"{{"header":{{}},"moves":[{{}},{{"special":"{name}"}}]}}"#);
            let read = import_jkf_string(&jkf).unwrap();
            assert_eq!(
                read.first().next().unwrap().recorded_move(),
                &MoveOrSpecialMove::Special(special_move(kind).into()),
                "{name}"
            );
            let kif = crate::kakinoki::export_kif(&read, &options);
            assert!(kif.contains(&format!("   1 {kif_name}")), "{name}: {kif}");
        }
    }

    #[test]
    fn win_and_loss_by_default_are_written_as_fusensho_and_fusenpai_with_what_follows() {
        for (kind, name) in [
            (SpecialMoveType::WinByDefault, "FUSENSHO"),
            (SpecialMoveType::LoseByDefault, "FUSENPAI"),
        ] {
            let mut record = Record::new(Position::new());
            let first = record.first().id();
            let ended = record
                .append_after(
                    first,
                    SpecialMove::from(special_move(kind)),
                    DoMoveOption::default(),
                )
                .unwrap();
            record
                .node_mut(ended)
                .unwrap()
                .set_comment("終局".to_owned());
            play(&mut record, first, "7g7f");

            let written = serde_json::to_value(export_jkf(&record)).unwrap();
            let entry = &written["moves"][1];
            assert_eq!(entry["special"], name);
            assert_eq!(entry["comments"], json!(["終局"]));
            assert_eq!(
                entry["forks"][0][0]["move"]["to"],
                json!({ "x": 7, "y": 6 })
            );
        }
    }

    /// 分岐の中に分岐を `depth` 段入れた JKF。
    fn nested_forks(depth: usize) -> String {
        let pawn = r#""move":{"color":0,"piece":"FU","from":{"x":7,"y":7},"to":{"x":7,"y":6}}"#;
        let mut entry = format!("{{{pawn}}}");
        for _ in 0..depth {
            entry = format!(r#"{{{pawn},"forks":[[{entry}]]}}"#);
        }
        format!(r#"{{"header":{{}},"moves":[{{}},{entry}]}}"#)
    }

    // serde_json の入れ子の上限（128 段。分岐1段で3段使う）を超える深さも読む。
    #[test]
    fn forks_nested_deeper_than_forty_levels_are_read() {
        for depth in [40, 41, 1_000] {
            assert!(import_jkf_string(&nested_forks(depth)).is_ok(), "{depth}");
        }
    }

    /// 分岐を1段ずつ再帰して書く書き方。浅い木の正解に使う。
    fn recursive_fork_of(
        siblings: Vec<Node<'_>>,
        before: &Position,
    ) -> Vec<JkfMoveWithForksAndInfo> {
        let mut position = before.clone();
        let mut entries = Vec::new();
        let mut siblings = siblings.into_iter();
        let mut at = siblings.next();
        let mut alternatives: Vec<Node<'_>> = siblings.collect();
        while let Some(node) = at {
            let Some(mut entry) = entry_of(node, &position, node.total_elapsed_ms()) else {
                break;
            };
            if !alternatives.is_empty() {
                let forks = alternatives
                    .iter()
                    .map(|alternative| recursive_fork_of(vec![*alternative], &position))
                    .collect();
                entry.forks = Some(forks);
            }
            entries.push(entry);
            if let MoveOrSpecialMove::Move(played) = node.recorded_move() {
                if !position.do_move(*played, FORCED) {
                    break;
                }
            }
            let mut children = written_children_of(node).into_iter();
            at = children.next();
            alternatives = children.collect();
        }
        entries
    }

    fn assert_written_as_recursively(record: &Record) {
        let first = record.first();
        let mut expected = vec![JkfMoveWithForksAndInfo {
            comments: comments_of(first.comment()),
            ..Default::default()
        }];
        expected.extend(recursive_fork_of(
            written_children_of(first),
            record.initial_position(),
        ));
        assert_eq!(export_jkf(record).moves, expected);
    }

    // 書き手は、分岐を明示のスタックに積み、消費時間の合計を手順に沿って足す。題材の棋譜と、分岐の中に時間のある木で、
    // 再帰して書き、ノードごとにルートまで戻って合計を足す書き方と同じ値を書く。
    #[test]
    fn the_jkf_written_without_recursion_is_the_jkf_written_recursively() {
        let subjects = concat!(env!("CARGO_MANIFEST_DIR"), "/data/tests");
        let mut read = 0;
        for format in std::fs::read_dir(subjects).unwrap() {
            for file in std::fs::read_dir(format.unwrap().path()).unwrap() {
                let path = file.unwrap().path();
                if path
                    .extension()
                    .is_some_and(|extension| extension == "json")
                {
                    let text = std::fs::read_to_string(&path).unwrap();
                    assert_written_as_recursively(&import_jkf_string(&text).unwrap());
                    read += 1;
                }
            }
        }
        assert!(read > 0);

        let mut record = Record::new(Position::new());
        let first = record.first().id();
        record.node_mut(first).unwrap().set_elapsed_ms(-0.0);
        let mut at = first;
        for (usi_move, elapsed_ms) in [("7g7f", 1500.0), ("3c3d", -0.0), ("2g2f", 3_661_999.0)] {
            at = play(&mut record, at, usi_move);
            record.node_mut(at).unwrap().set_elapsed_ms(elapsed_ms);
        }
        let opening = record.first().next().unwrap().id();
        let mut branch = play(&mut record, opening, "8c8d");
        record.node_mut(branch).unwrap().set_elapsed_ms(1234.5);
        branch = play(&mut record, branch, "6g6f");
        record.node_mut(branch).unwrap().set_elapsed_ms(-1500.0);
        let fork = play(&mut record, first, "2g2f");
        record.node_mut(fork).unwrap().set_elapsed_ms(5_400_000.0);
        special(&mut record, fork, "持将棋の宣言");
        assert_written_as_recursively(&record);
    }

    #[test]
    fn header_keys_are_kept_in_the_order_of_a_js_object() {
        let mut header = JkfHeader::new();
        for key in ["b", "2", "", "1", "01", "4294967295", "4294967294"] {
            header.insert(key, key);
        }
        header.insert("b", "again");
        let keys: Vec<_> = header.iter().map(|(key, _)| key).collect();
        assert_eq!(keys, ["1", "2", "4294967294", "b", "", "01", "4294967295"]);
        assert_eq!(header.get("b"), Some("again"));
    }

    #[test]
    fn a_js_number_is_written_without_a_fraction_when_it_is_whole() {
        let time = JkfTime {
            h: Some(-0.0),
            m: 1.5,
            s: f64::NAN,
        };
        assert_eq!(
            serde_json::to_string(&time).unwrap(),
            r#"{"h":0,"m":1.5,"s":null}"#
        );
    }

    #[test]
    fn trailing_js_whitespace_is_trimmed_from_comments() {
        assert_eq!(trim_end_js("a \u{feff}\n"), "a");
        assert_eq!(trim_end_js("a\u{85}"), "a\u{85}");
    }
}
