//! 指し手と読み筋の表記、駒の種類の字、USI の文字列、対局者名と見出しのキーの関数。局面は SFEN の文字列で受ける。

use oxshogi::{
    black_player_name, black_player_name_prefer_short, format_csa_move, format_kif_move,
    format_move, format_pv, format_special_move, kakinoki_to_metadata_key,
    metadata_key_to_kakinoki, next_color_from_usi, parse_moves, parse_pv, parse_usi_pv,
    piece_type_to_string_for_board, white_player_name, white_player_name_prefer_short, Color,
    DoMoveOption, FormatKifMoveOptions, FormatMoveOptions, InvalidMoveError, Move, PieceType,
    RecordMetadata, RecordMetadataKey, SpecialMove,
};
use serde::{Deserialize, Serialize};
use tsify::{Ts, Tsify};
use wasm_bindgen::prelude::{wasm_bindgen, JsError, JsValue};

use crate::record::position_from_sfen;
use crate::values::{from_js, metadata_from_js, seq_to_js, to_js, vec_from_js};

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

/// 手 `move` を、局面 `sfen`（指す前の局面）で読む文字列（`☗７六歩` など）にする。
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

/// 手 `move` を KIF の指し手の欄の文字列（`７六歩(77)` など）にする。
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

/// 手 `move` を CSA の指し手の文字列（`+7776FU` など）にする。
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

/// 手 `move` を USI の指し手の文字列（`7g7f` など）にする。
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
/// その側の語で書く。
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

/// 局面 `sfen` からの手の並び `pv` を、読み筋の文字列（`▲７六歩△３四歩` など）にする。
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

/// 局面 `sfen` からの読み筋の文字列 `text` を手の並びにする。読めない所から後は捨てる。
///
/// # Errors
///
/// `sfen` を読めないとき。
#[wasm_bindgen(js_name = parsePV, unchecked_return_type = "Move[]")]
pub fn parse_pv_text(sfen: &str, text: &str) -> Result<JsValue, JsError> {
    seq_to_js::<Move, _>(&parse_pv(&position_from_sfen(sfen)?, text))
}

/// 局面 `sfen` からの手の文字列 `text` を手の並びにし、読めなかった手も返す。`lastMove` は直前の手（`同` を読む）。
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

/// 局面 `sfen` からの USI の指し手の並び `usiMoves`（エンジンの `info … pv` の後ろ）を手の並びにする。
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

/// [`format_usi_pv_moves`] の書き方の指定。既定は、`formatMove` の表記で、直前の手が無く、手番の記号を `☗`・`☖` にする。
#[derive(Default, Deserialize, Tsify)]
#[serde(default, rename_all = "camelCase")]
pub struct FormatUsiPvMovesOptions {
    /// 読み筋の前の手。1手目の移動先がこの手と同じ升なら、升を `同　` と書く。
    #[tsify(optional)]
    pub last_move: Option<Move>,
    /// 真なら手番の記号を `▲`・`△` にする（`formatMove` の `compatible`）。`kif` が真なら使わない。
    #[tsify(optional)]
    pub compatible: bool,
    /// 真なら `formatKIFMove` の表記（`７六歩(77)` など。手番の記号を付けない）で書く。
    #[tsify(optional)]
    pub kif: bool,
}

/// 読み筋の1手を表示する値。
#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct FormattedMove {
    /// 手を表示する文字列。
    pub display_text: String,
    /// 指した側。
    pub color: Color,
    /// この手が王手か（指した後の局面で、手番の側の玉に王手がかかっているか）。
    pub is_check: bool,
}

/// 読み筋の手ごとの表示の値。読めなかった手があれば、その手の文字列を持ち、並びはその手の前まで。
#[derive(Serialize, Tsify)]
#[tsify(missing_as_null)]
pub struct FormattedMoves {
    /// 読めた手の表示の値。
    pub moves: Vec<FormattedMove>,
    /// 読めなかった手の文字列。全部読めたら `null`。
    pub invalid: Option<String>,
}

/// 局面 `sfen` からの USI の指し手の並び `usiMoves`（エンジンの `info … pv` の後ろ）を、手ごとの表示の値にする。
///
/// 手は `parseUSIPV` と同じく読み、読めない手（形が USI でない、指せない）で止める。表示の文字列は、1手ずつ
/// `formatMove`（`options.kif` が真なら `formatKIFMove`）を呼び、`doMove` で進めたものと同じ。`同` は直前の手から決め、
/// 1手目は `options.lastMove` から決める。
///
/// # Errors
///
/// `sfen` を読めないとき、`usiMoves` が文字列の並びでないとき、`options` が `FormatUsiPvMovesOptions` の形でないとき。
#[wasm_bindgen(js_name = formatUSIPVMoves)]
pub fn format_usi_pv_moves(
    sfen: &str,
    #[wasm_bindgen(js_name = usiMoves, unchecked_param_type = "string[]")] usi_moves: JsValue,
    options: Option<Ts<FormatUsiPvMovesOptions>>,
) -> Result<Ts<FormattedMoves>, JsError> {
    let options = options.map_or(Ok(FormatUsiPvMovesOptions::default()), |options| {
        from_js(&options)
    })?;
    let mut position = position_from_sfen(sfen)?;
    let (played, invalid) = parse_usi_pv(&position, vec_from_js::<String>(&usi_moves)?);
    let mut last_move = options.last_move;
    let mut moves = Vec::with_capacity(played.len());
    for played in played {
        let display_text = if options.kif {
            format_kif_move(
                played,
                FormatKifMoveOptions {
                    prev: last_move,
                    padding: false,
                },
            )
        } else {
            format_move(
                &position,
                played,
                FormatMoveOptions {
                    last_move,
                    compatible: options.compatible,
                },
            )
        };
        // `parse_usi_pv` が同じ局面から指せた手なので、合法かを見直さない。
        if !position.do_move(
            played,
            DoMoveOption {
                ignore_validation: true,
            },
        ) {
            break;
        }
        moves.push(FormattedMove {
            display_text,
            color: played.color(),
            is_check: position.is_checked(),
        });
        last_move = Some(played);
    }
    to_js(&FormattedMoves {
        moves,
        invalid: invalid.map(|error| error.data().to_owned()),
    })
}

/// 駒の種類 `type` を、盤の図に書く1字（`歩`・`龍` など）にする。成銀・成桂・成香は `全`・`圭`・`杏`。
///
/// # Errors
///
/// `type` が駒の種類の名前でないとき。
#[wasm_bindgen(js_name = pieceTypeToStringForBoard)]
pub fn piece_type_for_board(
    #[wasm_bindgen(js_name = type)] kind: Ts<PieceType>,
) -> Result<String, JsError> {
    Ok(piece_type_to_string_for_board(from_js(&kind)?).to_owned())
}

/// KIF の見出しの語 `key`（`先手`・`棋戦` など）を、見出しの標準のキーにする。標準のキーでなければ `undefined`。
///
/// # Errors
///
/// キーを JS の値にできなかったとき。
#[wasm_bindgen(js_name = kakinokiToMetadataKey)]
pub fn kakinoki_metadata_key(key: &str) -> Result<Option<Ts<RecordMetadataKey>>, JsError> {
    kakinoki_to_metadata_key(key)
        .as_ref()
        .map(to_js)
        .transpose()
}

/// 見出しの標準のキー `key` を、KIF の見出しの語にする。`kakinokiToMetadataKey` の逆。
///
/// # Errors
///
/// `key` が見出しの標準のキーの名前でないとき。
#[wasm_bindgen(js_name = metadataKeyToKakinoki)]
pub fn metadata_key_kakinoki(key: Ts<RecordMetadataKey>) -> Result<String, JsError> {
    Ok(metadata_key_to_kakinoki(from_js(&key)?).to_owned())
}

/// USI の `position` の文字列の、最後の局面の手番。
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

/// 先手の対局者名。無ければ `undefined`。
///
/// # Errors
///
/// `metadata` が見出しの形でないとき。
#[wasm_bindgen(js_name = getBlackPlayerName)]
pub fn black_player(metadata: Ts<RecordMetadata>) -> Result<Option<String>, JsError> {
    player_name(&metadata, black_player_name)
}

/// 後手の対局者名。無ければ `undefined`。
///
/// # Errors
///
/// `metadata` が見出しの形でないとき。
#[wasm_bindgen(js_name = getWhitePlayerName)]
pub fn white_player(metadata: Ts<RecordMetadata>) -> Result<Option<String>, JsError> {
    player_name(&metadata, white_player_name)
}

/// 先手の対局者名を省略名から探す。無ければ `undefined`。
///
/// # Errors
///
/// `metadata` が見出しの形でないとき。
#[wasm_bindgen(js_name = getBlackPlayerNamePreferShort)]
pub fn black_player_short(metadata: Ts<RecordMetadata>) -> Result<Option<String>, JsError> {
    player_name(&metadata, black_player_name_prefer_short)
}

/// 後手の対局者名を省略名から探す。無ければ `undefined`。
///
/// # Errors
///
/// `metadata` が見出しの形でないとき。
#[wasm_bindgen(js_name = getWhitePlayerNamePreferShort)]
pub fn white_player_short(metadata: Ts<RecordMetadata>) -> Result<Option<String>, JsError> {
    player_name(&metadata, white_player_name_prefer_short)
}
