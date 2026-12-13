//! カーソルのオブジェクト（JS の `RecordCursor`）。版の外の今の手（`docs/decisions.md` の「今の手の型の形を決めたこと」）。
//!
//! カーソルは書き換わるオブジェクトで、tsshogi の `Record` の今の手と同じく、動かす関数が中身を変える。版は引数で受ける。
//! 前の状態を残すなら `clone` する。

use oxshogi::{Color, GameOutcome, GameRules, NodeId, RecordCursor, UsiFormatOptions};
use tsify::Ts;
use wasm_bindgen::prelude::{wasm_bindgen, JsError, JsValue};

use crate::record::{position_from_sfen, JsRecord, JsRecordAndCursor};
use crate::values::{from_js, to_js, NodeView};

/// 今の手。今のノードと、分岐点ごとの選択と、今の局面を持つ。
#[wasm_bindgen(js_name = RecordCursor)]
pub struct JsRecordCursor {
    cursor: RecordCursor,
}

impl JsRecordCursor {
    pub(crate) fn new(cursor: RecordCursor) -> Self {
        Self { cursor }
    }

    pub(crate) fn cursor_mut(&mut self) -> &mut RecordCursor {
        &mut self.cursor
    }
}

fn nodes(nodes: Option<Vec<oxshogi::Node<'_>>>) -> Result<Option<Vec<Ts<NodeView>>>, JsError> {
    nodes
        .map(|nodes| {
            nodes
                .into_iter()
                .map(|node| to_js(&NodeView::of(node)))
                .collect()
        })
        .transpose()
}

#[wasm_bindgen(js_class = RecordCursor)]
impl JsRecordCursor {
    /// 版 `record` の開始局面にいて、全部の分岐点で最初の分岐を選ぶカーソル。
    #[wasm_bindgen(constructor)]
    pub fn constructor(record: &JsRecord) -> JsRecordCursor {
        Self {
            cursor: RecordCursor::new(record.record()),
        }
    }

    /// 同じ状態の別のカーソル。片方を動かしても、もう片方は変わらない。
    #[wasm_bindgen(js_name = clone)]
    pub fn duplicate(&self) -> JsRecordCursor {
        Self {
            cursor: self.cursor.clone(),
        }
    }

    /// 今のノード。tsshogi の `Record.current`。
    ///
    /// # Errors
    ///
    /// JS の値にできないとき。
    #[wasm_bindgen(getter)]
    pub fn current(&self) -> Result<Ts<NodeId>, JsError> {
        to_js(&self.cursor.current())
    }

    /// 今の局面の SFEN。手数の欄は今の手数に 1 を足した数。tsshogi の `Record.sfen`。
    #[wasm_bindgen(getter)]
    pub fn sfen(&self) -> String {
        self.cursor.sfen()
    }

    /// 今の局面の SFEN。手数の欄は 1。tsshogi の `Record.position`（の `sfen`）。
    #[wasm_bindgen(getter)]
    pub fn position(&self) -> String {
        self.cursor.position().sfen()
    }

    /// 今の局面が千日手か（同じ局面が4回目か）。tsshogi の `Record.repetition`。
    #[wasm_bindgen(getter)]
    pub fn repetition(&self) -> bool {
        self.cursor.is_repetition()
    }

    /// 開始局面から今の手までに、局面 `sfen` が現れた回数。tsshogi の `Record.getRepetitionCount`。
    ///
    /// # Errors
    ///
    /// `sfen` を読めないとき。
    #[wasm_bindgen(js_name = getRepetitionCount)]
    pub fn repetition_count(&self, sfen: &str) -> Result<usize, JsError> {
        Ok(self.cursor.repetition_count(&position_from_sfen(sfen)?))
    }

    /// 今の局面が連続王手の千日手なら、王手をかけ続けた側（負けた側）。でなければ `undefined`。
    /// tsshogi の `Record.perpetualCheck`。
    ///
    /// # Errors
    ///
    /// 手番を JS の値にできないとき。
    #[wasm_bindgen(getter, js_name = perpetualCheck)]
    pub fn perpetual_check(&self) -> Result<Option<Ts<Color>>, JsError> {
        self.cursor
            .perpetual_check()
            .as_ref()
            .map(to_js)
            .transpose()
    }

    /// 今の局面での終局（詰み・千日手・連続王手の千日手・トライ・最大手数）。終局でなければ `undefined`。tsshogi に無い。
    ///
    /// # Errors
    ///
    /// `rules` が `GameRules` の形でないとき。
    #[wasm_bindgen(js_name = judgeGameOutcome)]
    pub fn judge_game_outcome(
        &self,
        rules: Option<Ts<GameRules>>,
    ) -> Result<Option<Ts<GameOutcome>>, JsError> {
        let rules = rules.map_or(Ok(GameRules::default()), |rules| from_js(&rules))?;
        self.cursor
            .judge_game_outcome(&rules)
            .as_ref()
            .map(to_js)
            .transpose()
    }

    /// 版 `record` の USEN と、今のノードが入る手順の欄の番号（最初の欄が 0）。版が今のノードを持たなければ `undefined`。
    /// tsshogi の `Record.usen`。
    #[wasm_bindgen(unchecked_return_type = "[string, number] | undefined")]
    pub fn usen(&self, record: &JsRecord) -> JsValue {
        self.cursor
            .usen(record.record())
            .map_or(JsValue::UNDEFINED, |(usen, branch_index)| {
                // 欄の番号は 2^53 より小さい。
                js_sys::Array::of2(&usen.into(), &(branch_index as f64).into()).into()
            })
    }

    /// 今の手から先の部分木を、今の局面を開始局面とする新しい版にする。返すカーソルは新しい版の開始局面にいる。
    /// 版が今のノードを持たなければ `undefined`。tsshogi の `Record.getSubtree`。
    #[wasm_bindgen(js_name = getSubtree)]
    pub fn subtree(&self, record: &JsRecord) -> Option<JsRecordAndCursor> {
        self.cursor
            .subtree(record.record())
            .map(|(subtree, cursor)| JsRecordAndCursor::new(subtree, cursor))
    }

    /// 開始局面から今の手までの USI の `position` の文字列。版が今のノードを持たなければ `undefined`。
    /// tsshogi の `Record.usi`。
    pub fn usi(&self, record: &JsRecord) -> Option<String> {
        self.cursor.usi(record.record())
    }

    /// `usi` を、書き方の指定 `options` で書く。tsshogi の `Record.getUSI`。
    ///
    /// # Errors
    ///
    /// `options` が `USIFormatOptions` の形でないとき。
    #[wasm_bindgen(js_name = getUSI)]
    pub fn usi_with_options(
        &self,
        record: &JsRecord,
        options: Option<Ts<UsiFormatOptions>>,
    ) -> Result<Option<String>, JsError> {
        let options =
            options.map_or(Ok(UsiFormatOptions::default()), |options| from_js(&options))?;
        Ok(self.cursor.usi_with_options(record.record(), &options))
    }

    /// 開始局面から、今の手を通って選んでいる分岐を末端まで辿ったノード。tsshogi の `Record.moves`。
    /// 版が今のノードを持たなければ `undefined`。
    ///
    /// # Errors
    ///
    /// JS の値にできないとき。
    pub fn moves(&self, record: &JsRecord) -> Result<Option<Vec<Ts<NodeView>>>, JsError> {
        nodes(self.cursor.moves(record.record()))
    }

    /// 開始局面から今のノードまでのノード。tsshogi の `Record.movesBefore`。
    ///
    /// # Errors
    ///
    /// JS の値にできないとき。
    #[wasm_bindgen(js_name = movesBefore)]
    pub fn moves_before(&self, record: &JsRecord) -> Result<Option<Vec<Ts<NodeView>>>, JsError> {
        nodes(self.cursor.moves_before(record.record()))
    }

    /// 今の手から選んでいる分岐を末端まで辿った手数。tsshogi の `Record.length`。
    pub fn length(&self, record: &JsRecord) -> Option<usize> {
        self.cursor.length(record.record())
    }

    /// 今のノードを含む分岐の最初のノード。tsshogi の `Record.branchBegin`。
    ///
    /// # Errors
    ///
    /// JS の値にできないとき。
    #[wasm_bindgen(js_name = branchBegin)]
    pub fn branch_begin(&self, record: &JsRecord) -> Result<Option<Ts<NodeId>>, JsError> {
        self.cursor
            .branch_begin(record.record())
            .map(|node| to_js(&node.id()))
            .transpose()
    }

    /// ノード `node` が、その分岐点で選んでいる分岐か。tsshogi の `Node.activeBranch`。版に無いノードは偽。
    ///
    /// # Errors
    ///
    /// `node` を読めないとき。
    #[wasm_bindgen(js_name = isActiveBranch)]
    pub fn is_active_branch(&self, record: &JsRecord, node: Ts<NodeId>) -> Result<bool, JsError> {
        let node = from_js(&node)?;
        Ok(record
            .record()
            .node(node)
            .is_some_and(|node| self.cursor.is_active_branch(node)))
    }

    /// 1手戻る。動けたかを返す。tsshogi の `Record.goBack`。
    #[wasm_bindgen(js_name = goBack)]
    pub fn go_back(&mut self, record: &JsRecord) -> bool {
        self.cursor.go_back(record.record())
    }

    /// 選んでいる分岐へ1手進む。tsshogi の `Record.goForward`。
    #[wasm_bindgen(js_name = goForward)]
    pub fn go_forward(&mut self, record: &JsRecord) -> bool {
        self.cursor.go_forward(record.record())
    }

    /// 選んでいる分岐を辿って手数 `ply` へ動く。着いたかを返す。tsshogi の `Record.goto`。
    ///
    /// 数の比べ方は tsshogi と同じ: `ply` より大きい間は戻り、そのあと `ply` より小さい間は進む。小数ならどちらの
    /// 向きでも切り上げた手数に止まり、負の数なら開始局面へ、`NaN` なら動かない。
    pub fn goto(&mut self, record: &JsRecord, ply: f64) -> bool {
        let current = record
            .record()
            .node(self.cursor.current())
            .map(|node| node.ply());
        let Some(target) = goto_target(current, ply) else {
            return false;
        };
        // 着いたかは、`ply` そのものの手数に着いたか。
        #[allow(clippy::cast_precision_loss)]
        let exact = target as f64 == ply;
        self.cursor.goto(record.record(), target) && exact
    }

    /// ノード `node` へ動き、そこまでの分岐を選ぶ。tsshogi の `Record.gotoNode`。
    ///
    /// # Errors
    ///
    /// `node` を読めないとき。
    #[wasm_bindgen(js_name = gotoNode)]
    pub fn goto_node(&mut self, record: &JsRecord, node: Ts<NodeId>) -> Result<bool, JsError> {
        let node = from_js(&node)?;
        Ok(self.cursor.goto_node(record.record(), node))
    }

    /// 全部の分岐点で最初の分岐を選び直す。tsshogi の `Record.resetAllBranchSelection`。
    #[wasm_bindgen(js_name = resetAllBranchSelection)]
    pub fn reset_all_branch_selection(&mut self, record: &JsRecord) -> bool {
        self.cursor.reset_all_branch_selection(record.record())
    }

    /// 今の手を、同じ親の番号 `index` の分岐へ替える。tsshogi の `Record.switchBranchByIndex`。
    #[wasm_bindgen(js_name = switchBranchByIndex)]
    ///
    /// 0 以上の整数でない `index` は、tsshogi と同じくどの分岐とも一致しない（ほかの分岐の選択を外して偽を返す）。
    pub fn switch_branch_by_index(&mut self, record: &JsRecord, index: f64) -> bool {
        // 2^53 より小さい 0 以上の整数だけを番号として読む。
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = if index >= 0.0 && index.fract() == 0.0 && index < 9_007_199_254_740_992.0 {
            index as usize
        } else {
            usize::MAX
        };
        self.cursor.switch_branch_by_index(record.record(), index)
    }

    /// しおり `bookmark` のノードへ動く。tsshogi の `Record.jumpToBookmark`。
    #[wasm_bindgen(js_name = jumpToBookmark)]
    pub fn jump_to_bookmark(&mut self, record: &JsRecord, bookmark: &str) -> bool {
        self.cursor.jump_to_bookmark(record.record(), bookmark)
    }
}

/// tsshogi の `_goto` が止まる手数。`_goto` は `ply` より大きい間は戻り、そのあと `ply` より小さい間は進むので、
/// どちらの向きでも `ply` 以上で最小の手数（0 未満なら 0）。`NaN` と、版が今のノードを持たないときは `None`（動かない）。
fn goto_target(current: Option<usize>, ply: f64) -> Option<usize> {
    current?;
    if ply.is_nan() {
        return None;
    }
    // `as` は 0 未満を 0 に、大きすぎる数を `usize::MAX` に丸める。
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Some(ply.ceil() as usize)
}

#[cfg(test)]
mod tests {
    use super::goto_target;

    #[test]
    fn goto_stops_where_tsshogi_stops_for_any_number() {
        assert_eq!(goto_target(Some(3), 1.0), Some(1));
        assert_eq!(goto_target(Some(3), 1.5), Some(2));
        assert_eq!(goto_target(Some(0), 1.5), Some(2));
        assert_eq!(goto_target(Some(3), -1.0), Some(0));
        assert_eq!(goto_target(Some(3), 0.5), Some(1));
        assert_eq!(goto_target(Some(0), f64::INFINITY), Some(usize::MAX));
        assert_eq!(goto_target(Some(3), f64::NAN), None);
        assert_eq!(goto_target(Some(3), 3.0), Some(3));
        assert_eq!(goto_target(None, 1.0), None);
    }
}
