//! 局面の関数。局面は SFEN の文字列で受け、変えた局面も SFEN の文字列で返す。
//!
//! tsshogi の `Position` は書き換わるオブジェクトだが、JS へは変わらない文字列で渡す。版と同じく、呼んだ側の値は変わらない
//! （`docs/decisions.md` の「JS の API を揃えたこと」）。盤と持ち駒を表示に使うときは `positionFromSFEN` で値にする。

use oxshogi::{
    count_jishogi_declaration_point, count_jishogi_point, initial_position_type_to_sfen,
    judge_jishogi_declaration, Color, DoMoveOption, EditFrom, EditTo, InitialPositionType,
    JishogiDeclarationResult, JishogiDeclarationRule, Move, MoveFrom, Piece, PieceType, Position,
    PositionChange, RuleViolation, Square,
};
use serde::Serialize;
use tsify::{Ts, Tsify};
use wasm_bindgen::prelude::{wasm_bindgen, JsError};

use crate::record::position_from_sfen;
use crate::values::{from_js, to_js};

/// 局面の値。tsshogi の `Position` の、表示に使う中身。
#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
#[tsify(missing_as_null)]
pub struct PositionView {
    /// 局面の SFEN。手数は 1。
    pub sfen: String,
    /// 手番。
    pub color: Color,
    /// 盤の 81 升。添字は tsshogi の `Square.index`（`(段 - 1) * 9 + (9 - 筋)`）で、9一・8一…1一・9二…の順。空の升は `null`。
    pub board: Vec<Option<Piece>>,
    /// 先手の持ち駒。tsshogi の `Hand.counts` と同じ順（飛・角・金・銀・桂・香・歩）で、0 枚の駒も並べる。
    pub black_hand: Vec<HandCount>,
    /// 後手の持ち駒。
    pub white_hand: Vec<HandCount>,
    /// 手番の側の玉に王手がかかっているか。
    pub checked: bool,
}

/// 持ち駒の1種類の枚数。
#[derive(Serialize, Tsify)]
pub struct HandCount {
    /// 駒の種類。
    #[serde(rename = "type")]
    pub kind: PieceType,
    /// 枚数。
    pub count: i32,
}

impl PositionView {
    fn of(position: &Position) -> Self {
        let hand = |color: Color| {
            position
                .hand(color)
                .counts()
                .into_iter()
                .map(|(kind, count)| HandCount { kind, count })
                .collect()
        };
        Self {
            sfen: position.sfen(),
            color: position.color(),
            board: (1..=9)
                .flat_map(|rank| (1..=9).rev().map(move |file| Square::new(file, rank)))
                .map(|square| position.board().at(square))
                .collect(),
            black_hand: hand(Color::Black),
            white_hand: hand(Color::White),
            checked: position.is_checked(),
        }
    }
}

/// SFEN `sfen` を局面の値にする。読めなければ `undefined`。tsshogi の `Position.newBySFEN`。
///
/// # Errors
///
/// 局面を JS の値にできなかったとき。
#[wasm_bindgen(js_name = positionFromSFEN)]
pub fn position_from_sfen_view(sfen: &str) -> Result<Option<Ts<PositionView>>, JsError> {
    Position::from_sfen(sfen)
        .map(|position| to_js(&PositionView::of(&position)))
        .transpose()
}

/// `sfen` を局面の SFEN として読めるか。tsshogi の `Position.isValidSFEN`。
#[wasm_bindgen(js_name = isValidSFEN)]
pub fn is_valid_sfen(sfen: &str) -> bool {
    Position::from_sfen(sfen).is_some()
}

/// 手合割 `type` の開始局面の SFEN。tsshogi の `initialPositionTypeToSFEN`。
///
/// # Errors
///
/// `type` が手合割の名前でないとき。
#[wasm_bindgen(js_name = initialPositionTypeToSFEN)]
pub fn initial_position_type_sfen(
    #[wasm_bindgen(js_name = type)] kind: Ts<InitialPositionType>,
) -> Result<String, JsError> {
    Ok(initial_position_type_to_sfen(from_js(&kind)?).to_owned())
}

/// 局面 `sfen` で、`from`（升か、打つ駒の種類）から `to` へ動かす手。動かす駒が無ければ `undefined`。
/// 成るかは偽で作る。tsshogi の `Position.createMove`。
///
/// # Errors
///
/// `sfen` を読めないとき、`from`・`to` が升・駒の種類の形でないとき。
#[wasm_bindgen(js_name = createMove)]
pub fn create_move(
    sfen: &str,
    from: Ts<MoveFrom>,
    to: Ts<Square>,
) -> Result<Option<Ts<Move>>, JsError> {
    let position = position_from_sfen(sfen)?;
    position
        .create_move(from_js(&from)?, from_js(&to)?)
        .as_ref()
        .map(to_js)
        .transpose()
}

/// 局面 `sfen` で、USI の指し手 `usi` を手にする。読めないか動かす駒が無ければ `undefined`。
/// tsshogi の `Position.createMoveByUSI`。
///
/// # Errors
///
/// `sfen` を読めないとき。
#[wasm_bindgen(js_name = createMoveByUSI)]
pub fn create_move_by_usi(sfen: &str, usi: &str) -> Result<Option<Ts<Move>>, JsError> {
    position_from_sfen(sfen)?
        .create_move_by_usi(usi)
        .as_ref()
        .map(to_js)
        .transpose()
}

/// 局面 `sfen` で手 `move` が合法か。tsshogi の `Position.isValidMove`。
///
/// # Errors
///
/// `sfen` を読めないとき、`move` が手の形でないとき。
#[wasm_bindgen(js_name = isValidMove)]
pub fn is_valid_move(
    sfen: &str,
    #[wasm_bindgen(js_name = move)] played: Ts<Move>,
) -> Result<bool, JsError> {
    Ok(position_from_sfen(sfen)?.is_valid_move(from_js(&played)?))
}

/// 局面 `sfen` で手 `move` が打ち歩詰めか。tsshogi の `Position.isPawnDropMate`。
///
/// # Errors
///
/// `isValidMove` と同じ。
#[wasm_bindgen(js_name = isPawnDropMate)]
pub fn is_pawn_drop_mate(
    sfen: &str,
    #[wasm_bindgen(js_name = move)] played: Ts<Move>,
) -> Result<bool, JsError> {
    Ok(position_from_sfen(sfen)?.is_pawn_drop_mate(from_js(&played)?))
}

/// 局面 `sfen` で手 `move` を指した局面の SFEN（手数は 1）。指せなければ `undefined`。tsshogi の `Position.doMove`。
///
/// # Errors
///
/// `isValidMove` と同じ。`options` が `DoMoveOption` の形でないとき。
#[wasm_bindgen(js_name = doMove)]
pub fn do_move(
    sfen: &str,
    #[wasm_bindgen(js_name = move)] played: Ts<Move>,
    options: Option<Ts<DoMoveOption>>,
) -> Result<Option<String>, JsError> {
    let mut position = position_from_sfen(sfen)?;
    let options = options.map_or(Ok(DoMoveOption::default()), |options| from_js(&options))?;
    Ok(position
        .do_move(from_js(&played)?, options)
        .then(|| position.sfen()))
}

/// 局面 `sfen` の合法手の全部。tsshogi に無い。
///
/// # Errors
///
/// `sfen` を読めないとき。
#[wasm_bindgen(js_name = listLegalMoves)]
pub fn list_legal_moves(sfen: &str) -> Result<Vec<Ts<Move>>, JsError> {
    position_from_sfen(sfen)?
        .list_legal_moves()
        .iter()
        .map(to_js)
        .collect()
}

/// 局面 `sfen` で手番の側が詰んでいるか。tsshogi に無い。
///
/// # Errors
///
/// `sfen` を読めないとき。
#[wasm_bindgen(js_name = isCheckmate)]
pub fn is_checkmate(sfen: &str) -> Result<bool, JsError> {
    Ok(position_from_sfen(sfen)?.is_checkmate())
}

/// 局面 `sfen` で、升 `to` に利いている手番の側の駒の升。tsshogi の `Position.listAttackers`。
///
/// # Errors
///
/// `sfen` を読めないとき、`to` が升の形でないとき。
#[wasm_bindgen(js_name = listAttackers)]
pub fn list_attackers(sfen: &str, to: Ts<Square>) -> Result<Vec<Ts<Square>>, JsError> {
    position_from_sfen(sfen)?
        .list_attackers(from_js(&to)?)
        .iter()
        .map(to_js)
        .collect()
}

/// 局面 `sfen` で、駒 `piece` が升 `to` へ利く升。tsshogi の `Position.listAttackersByPiece`。
///
/// # Errors
///
/// `sfen` を読めないとき、`to`・`piece` が升・駒の形でないとき。
#[wasm_bindgen(js_name = listAttackersByPiece)]
pub fn list_attackers_by_piece(
    sfen: &str,
    to: Ts<Square>,
    piece: Ts<Piece>,
) -> Result<Vec<Ts<Square>>, JsError> {
    position_from_sfen(sfen)?
        .list_attackers_by_piece(from_js(&to)?, from_js(&piece)?)
        .iter()
        .map(to_js)
        .collect()
}

/// 局面 `sfen` の、将棋の規則に反した所（二歩・行き所の無い駒・王手の放置・駒の無い盤）。tsshogi に無い。
///
/// # Errors
///
/// `sfen` を読めないとき。
#[wasm_bindgen(js_name = listRuleViolations)]
pub fn list_rule_violations(sfen: &str) -> Result<Vec<Ts<RuleViolation>>, JsError> {
    position_from_sfen(sfen)?
        .list_rule_violations()
        .iter()
        .map(to_js)
        .collect()
}

/// 局面 `sfen` の編集で、`from` の駒を `to` へ動かせるか。tsshogi の `Position.isValidEditing`。
///
/// # Errors
///
/// `sfen` を読めないとき、`from`・`to` が編集の移動元・移動先の形でないとき。
#[wasm_bindgen(js_name = isValidEditing)]
pub fn is_valid_editing(sfen: &str, from: Ts<EditFrom>, to: Ts<EditTo>) -> Result<bool, JsError> {
    Ok(position_from_sfen(sfen)?.is_valid_editing(from_js(&from)?, from_js(&to)?))
}

/// 局面 `sfen` を `change` で編集した局面の SFEN（手数は 1）。編集できなければ `undefined`。tsshogi の `Position.edit`。
///
/// # Errors
///
/// `sfen` を読めないとき、`change` が `PositionChange` の形でないとき。
#[wasm_bindgen(js_name = editPosition)]
pub fn edit_position(sfen: &str, change: Ts<PositionChange>) -> Result<Option<String>, JsError> {
    let mut position = position_from_sfen(sfen)?;
    Ok(position.edit(from_js(&change)?).then(|| position.sfen()))
}

/// 局面 `sfen` の、`color` の側の駒の点数（大駒 5 点、ほか 1 点、玉 0 点）。tsshogi の `countJishogiPoint`。
///
/// # Errors
///
/// `sfen` を読めないとき、`color` が手番の値でないとき。
#[wasm_bindgen(js_name = countJishogiPoint)]
pub fn jishogi_point(sfen: &str, color: Ts<Color>) -> Result<f64, JsError> {
    // 点数は駒の数（40 枚）で決まる小さい整数で、f64 で正しく表せる。
    Ok(count_jishogi_point(&position_from_sfen(sfen)?, from_js(&color)?) as f64)
}

/// 局面 `sfen` の、`color` の側の入玉宣言の点数。tsshogi の `countJishogiDeclarationPoint`。
///
/// # Errors
///
/// `countJishogiPoint` と同じ。
#[wasm_bindgen(js_name = countJishogiDeclarationPoint)]
pub fn jishogi_declaration_point(sfen: &str, color: Ts<Color>) -> Result<f64, JsError> {
    Ok(count_jishogi_declaration_point(&position_from_sfen(sfen)?, from_js(&color)?) as f64)
}

/// 局面 `sfen` で `color` の側が規則 `rule` で入玉宣言したときの結果。tsshogi の `judgeJishogiDeclaration`。
///
/// # Errors
///
/// `countJishogiPoint` と同じ。`rule` が規則の名前でないとき。
#[wasm_bindgen(js_name = judgeJishogiDeclaration)]
pub fn jishogi_declaration(
    rule: Ts<JishogiDeclarationRule>,
    sfen: &str,
    color: Ts<Color>,
) -> Result<Ts<JishogiDeclarationResult>, JsError> {
    let result = judge_jishogi_declaration(
        from_js(&rule)?,
        &position_from_sfen(sfen)?,
        from_js(&color)?,
    );
    to_js(&result)
}
