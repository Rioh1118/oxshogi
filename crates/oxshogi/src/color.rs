//! 手番。

/// 手番。駒落ちでは上手が後手になる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(rename_all = "lowercase")
)]
pub enum Color {
    /// 先手
    Black,
    /// 後手
    White,
}

/// 反対の手番を返す。
pub const fn reverse_color(color: Color) -> Color {
    match color {
        Color::Black => Color::White,
        Color::White => Color::Black,
    }
}

/// SFEN の手番の文字（`b` か `w`）を返す。
pub const fn color_to_sfen(color: Color) -> &'static str {
    match color {
        Color::Black => "b",
        Color::White => "w",
    }
}

/// `sfen` が SFEN の手番の文字（`b` か `w`）なら真を返す。
pub fn is_valid_sfen_color(sfen: &str) -> bool {
    matches!(sfen, "b" | "w")
}

/// SFEN の手番の文字を読む。`b` なら先手、それ以外は全部後手を返す。
///
/// 読めない文字列を弾くなら、先に [`is_valid_sfen_color`] で見る。
pub fn parse_sfen_color(sfen: &str) -> Color {
    if sfen == "b" {
        Color::Black
    } else {
        Color::White
    }
}
