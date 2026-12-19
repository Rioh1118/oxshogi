//! 局面の関数。局面は SFEN の文字列で受け、変えた局面も SFEN の文字列で返す。
//!
//! 局面は書き換わるオブジェクトにせず、JS へは変わらない文字列で渡す。版と同じく、呼んだ側の値は変わらない
//! （`docs/decisions.md` の「JS の API を揃えたこと」）。盤と持ち駒を表示に使うときは `positionFromSFEN` で値にし、
//! 値から SFEN へは `positionToSFEN` で戻す。

use oxshogi::{
    count_jishogi_declaration_point, count_jishogi_point, initial_position_type_to_sfen,
    jkf_preset_to_sfen, judge_jishogi_declaration, Board, Color, DoMoveOption, EditFrom, EditTo,
    Hand, InitialPositionType, JishogiDeclarationResult, JishogiDeclarationRule, Move, MoveFrom,
    Piece, PieceType, Position, PositionChange, RuleViolation, Square, HAND_PIECE_TYPES,
};
use serde::{Deserialize, Serialize};
use tsify::{Ts, Tsify};
use wasm_bindgen::prelude::{wasm_bindgen, JsError, JsValue};

use crate::record::position_from_sfen;
use crate::values::{from_js, seq_to_js, to_js};

/// 局面の値。表示に使う中身を持つ。
#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
#[tsify(missing_as_null)]
pub struct PositionView {
    /// 局面の SFEN。手数は 1。
    pub sfen: String,
    /// 手番。
    pub color: Color,
    /// 盤の 81 升。添字は `(段 - 1) * 9 + (9 - 筋)` で、9一・8一…1一・9二…の順。空の升は `null`。
    pub board: Vec<Option<Piece>>,
    /// 先手の持ち駒。飛・角・金・銀・桂・香・歩の順で、0 枚の駒も並べる。
    pub black_hand: Vec<HandCount>,
    /// 後手の持ち駒。
    pub white_hand: Vec<HandCount>,
    /// 手番の側の玉に王手がかかっているか。
    pub checked: bool,
}

/// 持ち駒の1種類の枚数。
#[derive(Serialize, Deserialize, Tsify)]
pub struct HandCount {
    /// 駒の種類。
    #[serde(rename = "type")]
    pub kind: PieceType,
    /// 枚数。
    pub count: i32,
}

/// `positionToSFEN` が受ける局面の中身。欄の名前と形は `PositionView` と同じで、`PositionView` をそのまま渡せる。
#[derive(Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
#[tsify(missing_as_null)]
pub struct PositionParts {
    /// 手番。
    pub color: Color,
    /// 盤の 81 升。並びは `PositionView.board` と同じ。空の升は `null`。
    pub board: Vec<Option<Piece>>,
    /// 先手の持ち駒。並びは問わず、無い種類は 0 枚。
    pub black_hand: Vec<HandCount>,
    /// 後手の持ち駒。
    pub white_hand: Vec<HandCount>,
}

/// 盤の升を、`PositionView.board` の添字の順（9一・8一…1一・9二…）に並べる。
fn board_squares() -> impl Iterator<Item = Square> {
    (1..=9).flat_map(|rank| (1..=9).rev().map(move |file| Square::new(file, rank)))
}

impl PositionParts {
    fn into_position(self) -> Result<Position, JsError> {
        if self.board.len() != 81 {
            return Err(JsError::new(&format!(
                "board は 81 升でなければならない: {} 升",
                self.board.len()
            )));
        }
        let mut board = Board::new();
        board.clear();
        for (square, piece) in board_squares().zip(self.board) {
            if let Some(piece) = piece {
                board.set(square, piece);
            }
        }
        Ok(Position::from_parts(
            board,
            self.color,
            hand_of(&self.black_hand)?,
            hand_of(&self.white_hand)?,
        ))
    }
}

/// 持ち駒の並びを持ち駒にする。持ち駒にならない種類・負の枚数・同じ種類が2度あれば、どれかを理由にして断る。
fn hand_of(counts: &[HandCount]) -> Result<Hand, JsError> {
    let mut hand = Hand::new();
    let mut seen = Vec::with_capacity(counts.len());
    for &HandCount { kind, count } in counts {
        if !HAND_PIECE_TYPES.contains(&kind) {
            return Err(JsError::new(&format!("持ち駒にならない駒の種類: {kind:?}")));
        }
        if count < 0 {
            return Err(JsError::new(&format!("持ち駒の枚数が負: {kind:?} {count}")));
        }
        if seen.contains(&kind) {
            return Err(JsError::new(&format!(
                "持ち駒に同じ種類が2度ある: {kind:?}"
            )));
        }
        seen.push(kind);
        hand.set(kind, count);
    }
    Ok(hand)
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
            board: board_squares()
                .map(|square| position.board().at(square))
                .collect(),
            black_hand: hand(Color::Black),
            white_hand: hand(Color::White),
            checked: position.is_checked(),
        }
    }
}

/// SFEN `sfen` を局面の値にする。読めなければ `undefined`。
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

/// `sfen` を局面の SFEN として読めるか。
#[wasm_bindgen(js_name = isValidSFEN)]
pub fn is_valid_sfen(sfen: &str) -> bool {
    Position::from_sfen(sfen).is_some()
}

/// 手合割 `type` の開始局面の SFEN。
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

/// 局面の中身 `parts`（`PositionView` と同じ形の手番・盤・持ち駒）の SFEN（手数は 1）。`positionFromSFEN` の逆。
/// 駒の数と規則に反した配置は見ない（`positionFromSFEN` と同じ）。
///
/// # Errors
///
/// `parts` が `PositionParts` の形でないとき、盤が 81 升でないとき、持ち駒に持ち駒にならない種類・負の枚数・同じ種類の
/// 2度目があるとき、書いた SFEN を `positionFromSFEN` で読めないとき（持ち駒が 100 枚以上など）。
#[wasm_bindgen(js_name = positionToSFEN)]
pub fn position_to_sfen(parts: Ts<PositionParts>) -> Result<String, JsError> {
    let sfen = from_js(&parts)?.into_position()?.sfen();
    if !Position::is_valid_sfen(&sfen) {
        return Err(JsError::new(&format!(
            "positionFromSFEN で読めない SFEN になる: {sfen}"
        )));
    }
    Ok(sfen)
}

/// JKF の手合割の名前 `preset`（`initial.preset` の `"HIRATE"`・`"KY"`・`"5_L"` など）の開始局面の SFEN。JKF の
/// 読み手が読める名前の全部を引く。局面を `data` に書く `"OTHER"` と、知らない名前は `undefined`。
#[wasm_bindgen(js_name = jkfPresetToSFEN)]
pub fn jkf_preset_sfen(preset: &str) -> Option<String> {
    jkf_preset_to_sfen(preset).map(str::to_owned)
}

/// 局面 `sfen` で、`from`（升か、打つ駒の種類）から `to` へ動かす手。動かす駒が無ければ `undefined`。
/// 成るかは偽で作る。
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

/// 局面 `sfen` で手 `move` が合法か。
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

/// 局面 `sfen` で手 `move` が打ち歩詰めか。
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

/// 局面 `sfen` で手 `move` を指した局面の SFEN（手数は 1）。指せなければ `undefined`。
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

/// 局面 `sfen` の合法手の全部。
///
/// # Errors
///
/// `sfen` を読めないとき。
#[wasm_bindgen(js_name = listLegalMoves, unchecked_return_type = "Move[]")]
pub fn list_legal_moves(sfen: &str) -> Result<JsValue, JsError> {
    seq_to_js::<Move, _>(&position_from_sfen(sfen)?.list_legal_moves())
}

/// 局面 `sfen` で手番の側が詰んでいるか。
///
/// # Errors
///
/// `sfen` を読めないとき。
#[wasm_bindgen(js_name = isCheckmate)]
pub fn is_checkmate(sfen: &str) -> Result<bool, JsError> {
    Ok(position_from_sfen(sfen)?.is_checkmate())
}

/// 局面 `sfen` で、升 `to` に利いている手番の側の駒の升。
///
/// # Errors
///
/// `sfen` を読めないとき、`to` が升の形でないとき。
#[wasm_bindgen(js_name = listAttackers, unchecked_return_type = "Square[]")]
pub fn list_attackers(sfen: &str, to: Ts<Square>) -> Result<JsValue, JsError> {
    seq_to_js::<Square, _>(&position_from_sfen(sfen)?.list_attackers(from_js(&to)?))
}

/// 局面 `sfen` で、駒 `piece` が升 `to` へ利く升。
///
/// # Errors
///
/// `sfen` を読めないとき、`to`・`piece` が升・駒の形でないとき。
#[wasm_bindgen(js_name = listAttackersByPiece, unchecked_return_type = "Square[]")]
pub fn list_attackers_by_piece(
    sfen: &str,
    to: Ts<Square>,
    piece: Ts<Piece>,
) -> Result<JsValue, JsError> {
    seq_to_js::<Square, _>(
        &position_from_sfen(sfen)?.list_attackers_by_piece(from_js(&to)?, from_js(&piece)?),
    )
}

/// 局面 `sfen` の、将棋の規則に反した所（二歩・行き所の無い駒・王手の放置・駒の無い盤）。
///
/// # Errors
///
/// `sfen` を読めないとき。
#[wasm_bindgen(js_name = listRuleViolations, unchecked_return_type = "RuleViolation[]")]
pub fn list_rule_violations(sfen: &str) -> Result<JsValue, JsError> {
    seq_to_js::<RuleViolation, _>(&position_from_sfen(sfen)?.list_rule_violations())
}

/// 局面 `sfen` の編集で、`from` の駒を `to` へ動かせるか。
///
/// # Errors
///
/// `sfen` を読めないとき、`from`・`to` が編集の移動元・移動先の形でないとき。
#[wasm_bindgen(js_name = isValidEditing)]
pub fn is_valid_editing(sfen: &str, from: Ts<EditFrom>, to: Ts<EditTo>) -> Result<bool, JsError> {
    Ok(position_from_sfen(sfen)?.is_valid_editing(from_js(&from)?, from_js(&to)?))
}

/// 局面 `sfen` を `change` で編集した局面の SFEN（手数は 1）。編集できなければ `undefined`。
///
/// # Errors
///
/// `sfen` を読めないとき、`change` が `PositionChange` の形でないとき。
#[wasm_bindgen(js_name = editPosition)]
pub fn edit_position(sfen: &str, change: Ts<PositionChange>) -> Result<Option<String>, JsError> {
    let mut position = position_from_sfen(sfen)?;
    Ok(position.edit(from_js(&change)?).then(|| position.sfen()))
}

/// 局面 `sfen` の、`color` の側の駒の点数（大駒 5 点、ほか 1 点、玉 0 点）。
///
/// # Errors
///
/// `sfen` を読めないとき、`color` が手番の値でないとき。
#[wasm_bindgen(js_name = countJishogiPoint)]
pub fn jishogi_point(sfen: &str, color: Ts<Color>) -> Result<f64, JsError> {
    // 点数は駒の数（40 枚）で決まる小さい整数で、f64 で正しく表せる。
    Ok(count_jishogi_point(&position_from_sfen(sfen)?, from_js(&color)?) as f64)
}

/// 局面 `sfen` の、`color` の側の入玉宣言の点数。
///
/// # Errors
///
/// `countJishogiPoint` と同じ。
#[wasm_bindgen(js_name = countJishogiDeclarationPoint)]
pub fn jishogi_declaration_point(sfen: &str, color: Ts<Color>) -> Result<f64, JsError> {
    Ok(count_jishogi_declaration_point(&position_from_sfen(sfen)?, from_js(&color)?) as f64)
}

/// 局面 `sfen` で `color` の側が規則 `rule` で入玉宣言したときの結果。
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
