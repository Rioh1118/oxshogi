//! 指し手、読み筋、見出しの表記。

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

/// 読んだ指し手。読めない指し手があれば、その前で読み終える。
#[derive(Serialize, Tsify)]
#[tsify(missing_as_null)]
pub struct ParsedMoves {
    /// 読んだ指し手。
    pub moves: Vec<Move>,
    /// 読めなかった指し手の文字列。全部読めたら `null`。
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

/// 指し手を日本語の表記（`☗７六歩`）にする。`sfen` は指す前の局面。
///
/// # Errors
///
/// `sfen` を読めない場合と、引数の形が正しくない場合に例外を投げる。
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

/// 指し手を KIF の書き方（`７六歩(77)`）にする。
///
/// # Errors
///
/// 引数の形が正しくなければ例外を投げる。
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

/// 指し手を CSA の書き方（`+7776FU`）にする。
///
/// # Errors
///
/// `move` の形が正しくなければ例外を投げる。
#[wasm_bindgen(js_name = formatCSAMove)]
pub fn format_csa_move_text(
    #[wasm_bindgen(js_name = move)] played: Ts<Move>,
) -> Result<String, JsError> {
    Ok(format_csa_move(from_js(&played)?))
}

/// 指し手を USI の書き方（`7g7f`）にする。
///
/// # Errors
///
/// `move` の形が正しくなければ例外を投げる。
#[wasm_bindgen(js_name = formatUSIMove)]
pub fn format_usi_move(
    #[wasm_bindgen(js_name = move)] played: Ts<Move>,
) -> Result<String, JsError> {
    Ok(from_js(&played)?.usi())
}

/// 特殊な指し手の表記（`投了`）を返す。
///
/// `color` に手番を渡すと、反則は「先手の反則負け」のように、負けた側を示す表記になる。
///
/// # Errors
///
/// 引数の形が正しくなければ例外を投げる。
#[wasm_bindgen(js_name = formatSpecialMove)]
pub fn format_special_move_text(
    #[wasm_bindgen(js_name = move)] special: Ts<SpecialMove>,
    color: Option<Ts<Color>>,
) -> Result<String, JsError> {
    let color = color.as_ref().map(from_js).transpose()?;
    Ok(format_special_move(&from_js(&special)?, color))
}

/// 読み筋を、日本語の表記の指し手を続けた文字列（`▲７六歩△３四歩`）にする。`sfen` は最初の手を指す前の局面。
///
/// 移動元に駒がない手があれば、その手までを書く。
///
/// # Errors
///
/// `sfen` を読めない場合と、`pv` の形が正しくない場合に例外を投げる。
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

/// 日本語の表記の読み筋を、`sfen` の局面から読む。読めない指し手があれば、その前までを返す。
///
/// # Errors
///
/// `sfen` を読めなければ例外を投げる。
#[wasm_bindgen(js_name = parsePV, unchecked_return_type = "Move[]")]
pub fn parse_pv_text(sfen: &str, text: &str) -> Result<JsValue, JsError> {
    seq_to_js::<Move, _>(&parse_pv(&position_from_sfen(sfen)?, text))
}

/// 日本語の表記で続けて書かれた指し手を、`sfen` の局面から読む。合法手かどうかは検査しない。
///
/// `lastMove` は、最初の「同」が指す直前の指し手。
///
/// # Errors
///
/// `sfen` を読めない場合と、`lastMove` の形が正しくない場合に例外を投げる。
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

/// USI の指し手の並び（`info` の `pv` の値）を、`sfen` の局面から指し進めて読む。合法手でない手があれば、その前で読み終える。
///
/// # Errors
///
/// `sfen` を読めない場合と、`usiMoves` の形が正しくない場合に例外を投げる。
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

/// `formatUSIPVMoves` の設定。
#[derive(Default, Deserialize, Tsify)]
#[serde(default, rename_all = "camelCase")]
pub struct FormatUsiPvMovesOptions {
    /// 最初の手の直前の指し手。移動先が同じなら「同」と書く。
    #[tsify(optional)]
    pub last_move: Option<Move>,
    /// `true` なら、手番の記号に `☗` と `☖` ではなく `▲` と `△` を使う。`kif` が `true` なら無視する。
    #[tsify(optional)]
    pub compatible: bool,
    /// `true` なら、`formatKIFMove` の書き方にする。手番の記号は付かない。
    #[tsify(optional)]
    pub kif: bool,
}

/// 読み筋の1手。
#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct FormattedMove {
    /// 指し手の表記。
    pub display_text: String,
    /// 指した側。
    pub color: Color,
    /// 王手なら `true`。
    pub is_check: bool,
}

/// 読み筋の手ごとの表記。読めない指し手があれば、その前で終わる。
#[derive(Serialize, Tsify)]
#[tsify(missing_as_null)]
pub struct FormattedMoves {
    /// 読んだ指し手の表記。
    pub moves: Vec<FormattedMove>,
    /// 読めなかった指し手の文字列。全部読めたら `null`。
    pub invalid: Option<String>,
}

/// USI の指し手の並び（`info` の `pv` の値）を `parseUSIPV` と同じ規則で読み、1手ごとの表記にする。
///
/// # Errors
///
/// `sfen` を読めない場合と、引数の形が正しくない場合に例外を投げる。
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
        // `parse_usi_pv` が同じ局面から指せた手なので、合法手かどうかの検査を省く。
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

/// 盤面の図に使う1文字の駒の名前（`全`、`龍`）を返す。
///
/// # Errors
///
/// `type` が駒の種類の名前でなければ例外を投げる。
#[wasm_bindgen(js_name = pieceTypeToStringForBoard)]
pub fn piece_type_for_board(
    #[wasm_bindgen(js_name = type)] kind: Ts<PieceType>,
) -> Result<String, JsError> {
    Ok(piece_type_to_string_for_board(from_js(&kind)?).to_owned())
}

/// KIF の見出しの語（`先手`）に対応する標準のキー（`blackName`）を返す。対応するキーがなければ `undefined` を返す。
#[wasm_bindgen(js_name = kakinokiToMetadataKey)]
pub fn kakinoki_metadata_key(key: &str) -> Result<Option<Ts<RecordMetadataKey>>, JsError> {
    kakinoki_to_metadata_key(key)
        .as_ref()
        .map(to_js)
        .transpose()
}

/// 標準のキー（`blackName`）に対応する KIF の見出しの語（`先手`）を返す。
///
/// # Errors
///
/// `key` が標準のキーでなければ例外を投げる。
#[wasm_bindgen(js_name = metadataKeyToKakinoki)]
pub fn metadata_key_kakinoki(key: Ts<RecordMetadataKey>) -> Result<String, JsError> {
    Ok(metadata_key_to_kakinoki(from_js(&key)?).to_owned())
}

/// USI の `position` の、最後の指し手を指した後の手番を返す。USI の形をしているかどうかは検査しない。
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

/// 先手の名前を返す。なければ、省略形、下手の名前の順に探す。どれもなければ `undefined` を返す。
///
/// # Errors
///
/// `metadata` の形が正しくなければ例外を投げる。
#[wasm_bindgen(js_name = getBlackPlayerName)]
pub fn black_player(metadata: Ts<RecordMetadata>) -> Result<Option<String>, JsError> {
    player_name(&metadata, black_player_name)
}

/// 後手の名前を返す。なければ、省略形、上手の名前の順に探す。どれもなければ `undefined` を返す。
///
/// # Errors
///
/// `metadata` の形が正しくなければ例外を投げる。
#[wasm_bindgen(js_name = getWhitePlayerName)]
pub fn white_player(metadata: Ts<RecordMetadata>) -> Result<Option<String>, JsError> {
    player_name(&metadata, white_player_name)
}

/// 先手の名前の省略形を返す。なければ、先手の名前、下手の名前の順に探す。どれもなければ `undefined` を返す。
///
/// # Errors
///
/// `metadata` の形が正しくなければ例外を投げる。
#[wasm_bindgen(js_name = getBlackPlayerNamePreferShort)]
pub fn black_player_short(metadata: Ts<RecordMetadata>) -> Result<Option<String>, JsError> {
    player_name(&metadata, black_player_name_prefer_short)
}

/// 後手の名前の省略形を返す。なければ、後手の名前、上手の名前の順に探す。どれもなければ `undefined` を返す。
///
/// # Errors
///
/// `metadata` の形が正しくなければ例外を投げる。
#[wasm_bindgen(js_name = getWhitePlayerNamePreferShort)]
pub fn white_player_short(metadata: Ts<RecordMetadata>) -> Result<Option<String>, JsError> {
    player_name(&metadata, white_player_name_prefer_short)
}
