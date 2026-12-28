//! 局面の関数。局面は SFEN の文字列で受け渡す。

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

/// 局面の内容。
#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
#[tsify(missing_as_null)]
pub struct PositionView {
    /// 局面の SFEN。手数の欄は 1 になる。
    pub sfen: String,
    /// 手番。
    pub color: Color,
    /// 盤の 81 マス。9一、8一、…、1一、9二の順に並び、添字は `(段 - 1) * 9 + (9 - 筋)`。駒のないマス目は `null`。
    pub board: Vec<Option<Piece>>,
    /// 先手の持ち駒。飛、角、金、銀、桂、香、歩の順に並び、0 枚の駒も含む。
    pub black_hand: Vec<HandCount>,
    /// 後手の持ち駒。並びは `blackHand` と同じ。
    pub white_hand: Vec<HandCount>,
    /// 手番の側の玉に王手がかかっていれば `true`。
    pub checked: bool,
}

/// 持ち駒の1種類と、その枚数。
#[derive(Serialize, Deserialize, Tsify)]
pub struct HandCount {
    /// 駒の種類。
    #[serde(rename = "type")]
    pub kind: PieceType,
    /// 枚数。
    pub count: i32,
}

/// `positionToSFEN` に渡す局面の内容。`PositionView` をそのまま渡せる。
#[derive(Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
#[tsify(missing_as_null)]
pub struct PositionParts {
    /// 手番。
    pub color: Color,
    /// 盤の 81 マス。並びは `PositionView` の `board` と同じ。駒のないマス目は `null`。
    pub board: Vec<Option<Piece>>,
    /// 先手の持ち駒。順序は問わない。書かれていない種類は 0 枚とみなす。
    pub black_hand: Vec<HandCount>,
    /// 後手の持ち駒。順序は問わない。書かれていない種類は 0 枚とみなす。
    pub white_hand: Vec<HandCount>,
}

/// 盤のマス目を、`PositionView::board` の並びの順に返す。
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

/// SFEN の局面の内容を返す。読めなければ `undefined` を返す。
#[wasm_bindgen(js_name = positionFromSFEN)]
pub fn position_from_sfen_view(sfen: &str) -> Result<Option<Ts<PositionView>>, JsError> {
    Position::from_sfen(sfen)
        .map(|position| to_js(&PositionView::of(&position)))
        .transpose()
}

/// SFEN として読めるなら `true` を返す。
#[wasm_bindgen(js_name = isValidSFEN)]
pub fn is_valid_sfen(sfen: &str) -> bool {
    Position::from_sfen(sfen).is_some()
}

/// 名前の付いた開始局面の SFEN を返す。
///
/// # Errors
///
/// `type` が開始局面の名前でなければ例外を投げる。
#[wasm_bindgen(js_name = initialPositionTypeToSFEN)]
pub fn initial_position_type_sfen(
    #[wasm_bindgen(js_name = type)] kind: Ts<InitialPositionType>,
) -> Result<String, JsError> {
    Ok(initial_position_type_to_sfen(from_js(&kind)?).to_owned())
}

/// 局面の内容を SFEN にする。手数の欄は 1 になる。
///
/// 駒の総数と、規則に反しているかどうかは検査しない。
///
/// # Errors
///
/// 次のどれかに当てはまれば例外を投げる。
///
/// - `parts` の形が正しくない
/// - 盤が 81 マスでない
/// - 持ち駒に、玉か成った駒、負の枚数、同じ種類の重複がある
/// - 持ち駒の1種類が 100 枚以上あるなど、`positionFromSFEN` で読めない SFEN になる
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

/// JKF の手合割の名前（`"HIRATE"`、`"KY"`、`"5_L"`）に対応する開始局面の SFEN を返す。`"OTHER"` と知らない名前には `undefined` を返す。
#[wasm_bindgen(js_name = jkfPresetToSFEN)]
pub fn jkf_preset_sfen(preset: &str) -> Option<String> {
    jkf_preset_to_sfen(preset).map(str::to_owned)
}

/// 移動元と移動先から、手番の側の成らない指し手を作る。駒を打つ手では、`from` に駒の種類を渡す。
///
/// 合法手かどうかは検査しない。移動元のマス目に駒がなければ `undefined` を返す。
///
/// # Errors
///
/// `sfen` を読めない場合と、引数の形が正しくない場合に例外を投げる。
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

/// USI の指し手（`7g7f`）から、手番の側の指し手を作る。
///
/// 合法手かどうかは検査しない。読めない場合と、移動元のマス目に駒がない場合は `undefined` を返す。
///
/// # Errors
///
/// `sfen` を読めなければ例外を投げる。
#[wasm_bindgen(js_name = createMoveByUSI)]
pub fn create_move_by_usi(sfen: &str, usi: &str) -> Result<Option<Ts<Move>>, JsError> {
    position_from_sfen(sfen)?
        .create_move_by_usi(usi)
        .as_ref()
        .map(to_js)
        .transpose()
}

/// 手番の側の合法手なら `true` を返す。千日手は考慮しない。
///
/// # Errors
///
/// `sfen` を読めない場合と、`move` の形が正しくない場合に例外を投げる。
#[wasm_bindgen(js_name = isValidMove)]
pub fn is_valid_move(
    sfen: &str,
    #[wasm_bindgen(js_name = move)] played: Ts<Move>,
) -> Result<bool, JsError> {
    Ok(position_from_sfen(sfen)?.is_valid_move(from_js(&played)?))
}

/// 打ち歩詰めなら `true` を返す。歩を打つ手でなければ `false` を返す。
///
/// # Errors
///
/// `sfen` を読めない場合と、`move` の形が正しくない場合に例外を投げる。
#[wasm_bindgen(js_name = isPawnDropMate)]
pub fn is_pawn_drop_mate(
    sfen: &str,
    #[wasm_bindgen(js_name = move)] played: Ts<Move>,
) -> Result<bool, JsError> {
    Ok(position_from_sfen(sfen)?.is_pawn_drop_mate(from_js(&played)?))
}

/// 指し手を指した後の局面の SFEN を返す。手数の欄は 1 になる。合法手でなければ `undefined` を返す。
///
/// `options.ignoreValidation` が `true` なら、合法手かどうかを検査しない。その場合も、移動元に駒がなければ `undefined` を返す。
///
/// # Errors
///
/// `sfen` を読めない場合と、引数の形が正しくない場合に例外を投げる。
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

/// 手番の側の合法手を返す。千日手は考慮しない。
///
/// # Errors
///
/// `sfen` を読めなければ例外を投げる。
#[wasm_bindgen(js_name = listLegalMoves, unchecked_return_type = "Move[]")]
pub fn list_legal_moves(sfen: &str) -> Result<JsValue, JsError> {
    seq_to_js::<Move, _>(&position_from_sfen(sfen)?.list_legal_moves())
}

/// 手番の側が詰んでいるなら `true` を返す。
///
/// # Errors
///
/// `sfen` を読めなければ例外を投げる。
#[wasm_bindgen(js_name = isCheckmate)]
pub fn is_checkmate(sfen: &str) -> Result<bool, JsError> {
    Ok(position_from_sfen(sfen)?.is_checkmate())
}

/// `to` に利きのある、両者の駒のマス目を返す。
///
/// # Errors
///
/// `sfen` を読めない場合と、`to` の形が正しくない場合に例外を投げる。
#[wasm_bindgen(js_name = listAttackers, unchecked_return_type = "Square[]")]
pub fn list_attackers(sfen: &str, to: Ts<Square>) -> Result<JsValue, JsError> {
    seq_to_js::<Square, _>(&position_from_sfen(sfen)?.list_attackers(from_js(&to)?))
}

/// `to` に利きのある、`piece` と同じ駒のマス目を返す。動かすと玉が取られる駒も含む。
///
/// # Errors
///
/// `sfen` を読めない場合と、引数の形が正しくない場合に例外を投げる。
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

/// 規則に反した所を全部返す。盤に駒がない、二歩、行き所のない駒、王手の放置を調べる。
///
/// # Errors
///
/// `sfen` を読めなければ例外を投げる。
#[wasm_bindgen(js_name = listRuleViolations, unchecked_return_type = "RuleViolation[]")]
pub fn list_rule_violations(sfen: &str) -> Result<JsValue, JsError> {
    seq_to_js::<RuleViolation, _>(&position_from_sfen(sfen)?.list_rule_violations())
}

/// 局面の編集で、駒を `from` から `to` に動かせるなら `true` を返す。
///
/// 将棋の規則は検査しない。玉は持ち駒にできない。
///
/// # Errors
///
/// `sfen` を読めない場合と、引数の形が正しくない場合に例外を投げる。
#[wasm_bindgen(js_name = isValidEditing)]
pub fn is_valid_editing(sfen: &str, from: Ts<EditFrom>, to: Ts<EditTo>) -> Result<bool, JsError> {
    Ok(position_from_sfen(sfen)?.is_valid_editing(from_js(&from)?, from_js(&to)?))
}

/// 編集した後の局面の SFEN を返す。手数の欄は 1 になる。駒を動かせなければ `undefined` を返す。
///
/// 手番は変えない。盤のマス目どうしで動かすと、2つのマス目の駒が入れ替わる。持ち駒にした駒は、成る前の種類に戻る。
///
/// # Errors
///
/// `sfen` を読めない場合と、`change` の形が正しくない場合に例外を投げる。
#[wasm_bindgen(js_name = editPosition)]
pub fn edit_position(sfen: &str, change: Ts<PositionChange>) -> Result<Option<String>, JsError> {
    let mut position = position_from_sfen(sfen)?;
    Ok(position.edit(from_js(&change)?).then(|| position.sfen()))
}

/// 持将棋の点数を数える。玉以外の盤の駒と持ち駒を、角と飛は5点、他は1点とする。
///
/// 局面にない駒は、駒落ちで上手が落とした駒とみなして、後手の点数に加える。
///
/// # Errors
///
/// `sfen` を読めない場合と、`color` の形が正しくない場合に例外を投げる。
#[wasm_bindgen(js_name = countJishogiPoint)]
pub fn jishogi_point(sfen: &str, color: Ts<Color>) -> Result<f64, JsError> {
    Ok(count_jishogi_point(&position_from_sfen(sfen)?, from_js(&color)?) as f64)
}

/// 入玉宣言の点数を数える。`countJishogiPoint` と異なり、盤の駒は敵陣にあるものだけを数える。
///
/// # Errors
///
/// `sfen` を読めない場合と、`color` の形が正しくない場合に例外を投げる。
#[wasm_bindgen(js_name = countJishogiDeclarationPoint)]
pub fn jishogi_declaration_point(sfen: &str, color: Ts<Color>) -> Result<f64, JsError> {
    Ok(count_jishogi_declaration_point(&position_from_sfen(sfen)?, from_js(&color)?) as f64)
}

/// `color` の側の入玉宣言を、`rule` の規則で判定する。持ち時間は考慮しない。
///
/// # Errors
///
/// `sfen` を読めない場合と、引数の形が正しくない場合に例外を投げる。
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
