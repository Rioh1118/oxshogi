//! 指し手と読み筋の表記、USI の文字列、対局者名の関数。局面は SFEN の文字列で受ける。

use oxshogi::{
    black_player_name, black_player_name_prefer_short, format_csa_move, format_kif_move,
    format_move, format_pv, format_special_move, next_color_from_usi, parse_moves, parse_pv,
    parse_usi_pv, white_player_name, white_player_name_prefer_short, Color, FormatKifMoveOptions,
    FormatMoveOptions, InvalidMoveError, Move, RecordMetadata, SpecialMove,
};
use serde::Serialize;
use tsify::{Ts, Tsify};
use wasm_bindgen::prelude::{wasm_bindgen, JsError, JsValue};

use crate::record::position_from_sfen;
use crate::values::{from_js, metadata_from_js, to_js, vec_from_js};

/// 文字列から読んだ手の並び。読めなかった手があれば、その手の文字列を持ち、並びはその手の前まで。
#[derive(Serialize, Tsify)]
#[tsify(missing_as_null)]
pub struct ParsedMoves {
    /// 読めた手。
    pub moves: Vec<Move>,
    /// 読めなかった手の文字列。全部読めたら `null`。
    pub invalid: Option<String>,
}

impl ParsedMoves {
    fn of((moves, error): (Vec<Move>, Option<InvalidMoveError>)) -> Self {
        Self {
            moves,
            invalid: error.map(|error| error.data().to_owned()),
        }
    }
}

/// 手 `move` を、局面 `sfen`（指す前の局面）で読む文字列（`☗７六歩` など）にする。tsshogi の `formatMove`。
///
/// # Errors
///
/// `sfen` を読めないとき、`move`・`options` が手・`FormatMoveOptions` の形でないとき。
#[wasm_bindgen(js_name = formatMove)]
pub fn format_move_text(
    sfen: &str,
    #[wasm_bindgen(js_name = move)] played: Ts<Move>,
    options: Option<Ts<FormatMoveOptions>>,
) -> Result<String, JsError> {
    let options = options.map_or(Ok(FormatMoveOptions::default()), |options| {
        from_js(&options)
    })?;
    Ok(format_move(
        &position_from_sfen(sfen)?,
        from_js(&played)?,
        options,
    ))
}

/// 手 `move` を KIF の指し手の欄の文字列（`７六歩(77)` など）にする。tsshogi の `formatKIFMove`。
///
/// # Errors
///
/// `move`・`options` が手・`FormatKifMoveOptions` の形でないとき。
#[wasm_bindgen(js_name = formatKIFMove)]
pub fn format_kif_move_text(
    #[wasm_bindgen(js_name = move)] played: Ts<Move>,
    options: Option<Ts<FormatKifMoveOptions>>,
) -> Result<String, JsError> {
    let options = options.map_or(Ok(FormatKifMoveOptions::default()), |options| {
        from_js(&options)
    })?;
    Ok(format_kif_move(from_js(&played)?, options))
}

/// 手 `move` を CSA の指し手の文字列（`+7776FU` など）にする。tsshogi の `formatCSAMove`。
///
/// # Errors
///
/// `move` が手の形でないとき。
#[wasm_bindgen(js_name = formatCSAMove)]
pub fn format_csa_move_text(
    #[wasm_bindgen(js_name = move)] played: Ts<Move>,
) -> Result<String, JsError> {
    Ok(format_csa_move(from_js(&played)?))
}

/// 手 `move` を USI の指し手の文字列（`7g7f` など）にする。tsshogi の `Move.usi`。
///
/// # Errors
///
/// `move` が手の形でないとき。
#[wasm_bindgen(js_name = formatUSIMove)]
pub fn format_usi_move(
    #[wasm_bindgen(js_name = move)] played: Ts<Move>,
) -> Result<String, JsError> {
    Ok(from_js(&played)?.usi())
}

/// 特殊な指し手 `move` を表示する文字列（`投了` など）にする。`color` を渡すと、手番で語の変わる手（`勝ち宣言` など）を
/// その側の語で書く。tsshogi の `formatSpecialMove`。
///
/// # Errors
///
/// `move`・`color` が特殊な指し手・手番の形でないとき。
#[wasm_bindgen(js_name = formatSpecialMove)]
pub fn format_special_move_text(
    #[wasm_bindgen(js_name = move)] special: Ts<SpecialMove>,
    color: Option<Ts<Color>>,
) -> Result<String, JsError> {
    let color = color.as_ref().map(from_js).transpose()?;
    Ok(format_special_move(&from_js(&special)?, color))
}

/// 局面 `sfen` からの手の並び `pv` を、読み筋の文字列（`▲７六歩△３四歩` など）にする。tsshogi の `formatPV`。
///
/// # Errors
///
/// `sfen` を読めないとき、`pv` が手の並びの形でないとき。
#[wasm_bindgen(js_name = formatPV)]
pub fn format_pv_text(
    sfen: &str,
    #[wasm_bindgen(unchecked_param_type = "Move[]")] pv: JsValue,
) -> Result<String, JsError> {
    Ok(format_pv(
        &position_from_sfen(sfen)?,
        &vec_from_js::<Move>(&pv)?,
    ))
}

/// 局面 `sfen` からの読み筋の文字列 `text` を手の並びにする。読めない所から後は捨てる。tsshogi の `parsePV`。
///
/// # Errors
///
/// `sfen` を読めないとき。
#[wasm_bindgen(js_name = parsePV)]
pub fn parse_pv_text(sfen: &str, text: &str) -> Result<Vec<Ts<Move>>, JsError> {
    parse_pv(&position_from_sfen(sfen)?, text)
        .iter()
        .map(to_js)
        .collect()
}

/// 局面 `sfen` からの手の文字列 `text` を手の並びにし、読めなかった手も返す。`lastMove` は直前の手（`同` を読む）。
/// tsshogi の `parseMoves`（tsshogi は `[手の並び, Error]` を返す）。
///
/// # Errors
///
/// `sfen` を読めないとき、`lastMove` が手の形でないとき。
#[wasm_bindgen(js_name = parseMoves)]
pub fn parse_moves_text(
    sfen: &str,
    text: &str,
    #[wasm_bindgen(js_name = lastMove)] last_move: Option<Ts<Move>>,
) -> Result<Ts<ParsedMoves>, JsError> {
    let last_move = last_move.as_ref().map(from_js).transpose()?;
    to_js(&ParsedMoves::of(parse_moves(
        &position_from_sfen(sfen)?,
        text,
        last_move,
    )))
}

/// 局面 `sfen` からの USI の指し手の並び `usiMoves`（エンジンの `info … pv` の後ろ）を手の並びにする。tsshogi に無い。
///
/// # Errors
///
/// `sfen` を読めないとき。
#[wasm_bindgen(js_name = parseUSIPV)]
pub fn parse_usi_pv_moves(
    sfen: &str,
    #[wasm_bindgen(js_name = usiMoves, unchecked_param_type = "string[]")] usi_moves: JsValue,
) -> Result<Ts<ParsedMoves>, JsError> {
    to_js(&ParsedMoves::of(parse_usi_pv(
        &position_from_sfen(sfen)?,
        vec_from_js::<String>(&usi_moves)?,
    )))
}

/// USI の `position` の文字列の、最後の局面の手番。tsshogi の `getNextColorFromUSI`。
///
/// # Errors
///
/// 手番を JS の値にできなかったとき。
#[wasm_bindgen(js_name = getNextColorFromUSI)]
pub fn next_color(usi: &str) -> Result<Ts<Color>, JsError> {
    to_js(&next_color_from_usi(usi))
}

fn player_name(
    metadata: &Ts<RecordMetadata>,
    find: fn(&RecordMetadata) -> Option<&str>,
) -> Result<Option<String>, JsError> {
    Ok(find(&metadata_from_js(metadata)?).map(str::to_owned))
}

/// 先手の対局者名。無ければ `undefined`。tsshogi の `getBlackPlayerName`。
///
/// # Errors
///
/// `metadata` が見出しの形でないとき。
#[wasm_bindgen(js_name = getBlackPlayerName)]
pub fn black_player(metadata: Ts<RecordMetadata>) -> Result<Option<String>, JsError> {
    player_name(&metadata, black_player_name)
}

/// 後手の対局者名。無ければ `undefined`。tsshogi の `getWhitePlayerName`。
///
/// # Errors
///
/// `metadata` が見出しの形でないとき。
#[wasm_bindgen(js_name = getWhitePlayerName)]
pub fn white_player(metadata: Ts<RecordMetadata>) -> Result<Option<String>, JsError> {
    player_name(&metadata, white_player_name)
}

/// 先手の対局者名を省略名から探す。無ければ `undefined`。tsshogi の `getBlackPlayerNamePreferShort`。
///
/// # Errors
///
/// `metadata` が見出しの形でないとき。
#[wasm_bindgen(js_name = getBlackPlayerNamePreferShort)]
pub fn black_player_short(metadata: Ts<RecordMetadata>) -> Result<Option<String>, JsError> {
    player_name(&metadata, black_player_name_prefer_short)
}

/// 後手の対局者名を省略名から探す。無ければ `undefined`。tsshogi の `getWhitePlayerNamePreferShort`。
///
/// # Errors
///
/// `metadata` が見出しの形でないとき。
#[wasm_bindgen(js_name = getWhitePlayerNamePreferShort)]
pub fn white_player_short(metadata: Ts<RecordMetadata>) -> Result<Option<String>, JsError> {
    player_name(&metadata, white_player_name_prefer_short)
}
