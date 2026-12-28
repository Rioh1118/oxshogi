//! JavaScript の `RecordCursor`。

use oxshogi::{
    Color, ElapsedTotals, GameOutcome, GameRules, NodeId, Record, RecordCursor, UsiFormatOptions,
};
use tsify::Ts;
use wasm_bindgen::prelude::{wasm_bindgen, JsError, JsValue};

use crate::record::{position_from_sfen, JsRecord, JsRecordAndCursor};
use crate::values::{from_js, seq_to_js, to_js, NodeView};

/// 今の手、その局面、選んでいる分岐の組。動かす関数を呼ぶと、このオブジェクトが変わる。
///
/// `record` には、このカーソルを作った棋譜か、それを編集した棋譜を渡す。
/// 今の手がその棋譜にない場合は、何も変えずに `false` または `undefined` を返す。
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

/// ノードの一覧を `NodeView` の配列にする。`None` は `undefined` にする。
fn nodes(record: &Record, nodes: Option<Vec<oxshogi::Node<'_>>>) -> Result<JsValue, JsError> {
    let Some(nodes) = nodes else {
        return Ok(JsValue::UNDEFINED);
    };
    let mut totals = ElapsedTotals::new(record);
    seq_to_js::<NodeView, _>(
        nodes
            .into_iter()
            .map(|node| NodeView::of(node, &mut totals)),
    )
}

#[wasm_bindgen(js_class = RecordCursor)]
impl JsRecordCursor {
    /// `record` の開始局面を今の手とするカーソルを作る。
    #[wasm_bindgen(constructor)]
    pub fn constructor(record: &JsRecord) -> JsRecordCursor {
        Self {
            cursor: RecordCursor::new(record.record()),
        }
    }

    /// カーソルを複製する。片方を動かしても、もう片方は変わらない。
    #[wasm_bindgen(js_name = clone)]
    pub fn duplicate(&self) -> JsRecordCursor {
        Self {
            cursor: self.cursor.clone(),
        }
    }

    /// 今の手のノードの識別子。
    #[wasm_bindgen(getter)]
    pub fn current(&self) -> Result<Ts<NodeId>, JsError> {
        to_js(&self.cursor.current())
    }

    /// 今の手を指した後の局面の SFEN。手数の欄は、次の手の手数になる。
    #[wasm_bindgen(getter)]
    pub fn sfen(&self) -> String {
        self.cursor.sfen()
    }

    /// 今の手を指した後の局面の SFEN。手数の欄は 1 になる。
    #[wasm_bindgen(getter)]
    pub fn position(&self) -> String {
        self.cursor.position().sfen()
    }

    /// 今の局面が、開始局面からの手順の中で4回以上現れていれば `true`。
    #[wasm_bindgen(getter)]
    pub fn repetition(&self) -> bool {
        self.cursor.is_repetition()
    }

    /// 開始局面から今の手までの手順に、`sfen` の局面が現れた回数を返す。
    ///
    /// # Errors
    ///
    /// `sfen` を読めなければ例外を投げる。
    #[wasm_bindgen(js_name = getRepetitionCount)]
    pub fn repetition_count(&self, sfen: &str) -> Result<usize, JsError> {
        Ok(self.cursor.repetition_count(&position_from_sfen(sfen)?))
    }

    /// 連続王手の千日手なら、王手を続けた側。違えば `undefined`。
    #[wasm_bindgen(getter, js_name = perpetualCheck)]
    pub fn perpetual_check(&self) -> Result<Option<Ts<Color>>, JsError> {
        self.cursor
            .perpetual_check()
            .as_ref()
            .map(to_js)
            .transpose()
    }

    /// 今の手で対局が終わっているかを判定する。終わっていなければ `undefined` を返す。
    ///
    /// 詰み、手詰まり、トライ、千日手、連続王手の千日手、最大手数を判定する。投了のように、局面と手順から決まらない終局は判定しない。
    ///
    /// # Errors
    ///
    /// `rules` の形が正しくなければ例外を投げる。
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

    /// 棋譜の USEN と、今の手がある手順の番号を返す。番号は 0 から数え、`importUSEN` の `branchIndex` に渡せる。
    #[wasm_bindgen(unchecked_return_type = "[string, number] | undefined")]
    pub fn usen(&self, record: &JsRecord) -> JsValue {
        self.cursor
            .usen(record.record())
            .map_or(JsValue::UNDEFINED, |(usen, branch_index)| {
                js_sys::Array::of2(&usen.into(), &(branch_index as f64).into()).into()
            })
    }

    /// 今の局面を開始局面とし、今の手の後の手を全部持つ棋譜を取り出す。返すカーソルは、その開始局面を指す。
    #[wasm_bindgen(js_name = getSubtree)]
    pub fn subtree(&self, record: &JsRecord) -> Option<JsRecordAndCursor> {
        self.cursor
            .subtree(record.record())
            .map(|(subtree, cursor)| JsRecordAndCursor::new(subtree, cursor))
    }

    /// 開始局面から今の手までを USI の `position` にする。
    pub fn usi(&self, record: &JsRecord) -> Option<String> {
        self.cursor.usi(record.record())
    }

    /// 開始局面から今の手までを、`options` の設定で USI の `position` にする。
    ///
    /// # Errors
    ///
    /// `options` の形が正しくなければ例外を投げる。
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

    /// 今の手を通る手順のノードを、最初のノードから末端まで返す。今の手より後は、選んでいる分岐をたどる。
    #[wasm_bindgen(unchecked_return_type = "NodeView[] | undefined")]
    pub fn moves(&self, record: &JsRecord) -> Result<JsValue, JsError> {
        nodes(record.record(), self.cursor.moves(record.record()))
    }

    /// 最初のノードから今の手までのノードを返す。
    #[wasm_bindgen(js_name = movesBefore, unchecked_return_type = "NodeView[] | undefined")]
    pub fn moves_before(&self, record: &JsRecord) -> Result<JsValue, JsError> {
        nodes(record.record(), self.cursor.moves_before(record.record()))
    }

    /// 今の手を通る手順の、末端の手数を返す。
    pub fn length(&self, record: &JsRecord) -> Option<usize> {
        self.cursor.length(record.record())
    }

    /// 今の手と同じ局面から指した手のうち、最初の分岐のノードを返す。
    #[wasm_bindgen(js_name = branchBegin)]
    pub fn branch_begin(&self, record: &JsRecord) -> Result<Option<Ts<NodeId>>, JsError> {
        self.cursor
            .branch_begin(record.record())
            .map(|node| to_js(&node.id()))
            .transpose()
    }

    /// `node` が選んでいる分岐なら `true` を返す。棋譜にないノードなら `false` を返す。
    ///
    /// # Errors
    ///
    /// `node` の形が正しくなければ例外を投げる。
    #[wasm_bindgen(js_name = isActiveBranch)]
    pub fn is_active_branch(&self, record: &JsRecord, node: Ts<NodeId>) -> Result<bool, JsError> {
        let node = from_js(&node)?;
        Ok(record
            .record()
            .node(node)
            .is_some_and(|node| self.cursor.is_active_branch(node)))
    }

    /// 1手戻る。戻れなければ `false` を返す。
    #[wasm_bindgen(js_name = goBack)]
    pub fn go_back(&mut self, record: &JsRecord) -> bool {
        self.cursor.go_back(record.record())
    }

    /// 選んでいる分岐に1手進む。進めなければ `false` を返す。
    #[wasm_bindgen(js_name = goForward)]
    pub fn go_forward(&mut self, record: &JsRecord) -> bool {
        self.cursor.go_forward(record.record())
    }

    /// 今の手を通る手順の、`ply` 手目に移る。その手数に着けば `true` を返す。
    ///
    /// 手順が `ply` 手目より短ければ、末端まで進んで `false` を返す。
    /// 小数は切り上げ、負の数は 0 とみなして移るが、`false` を返す。`NaN` なら動かない。
    pub fn goto(&mut self, record: &JsRecord, ply: f64) -> bool {
        let current = record
            .record()
            .node(self.cursor.current())
            .map(|node| node.ply());
        let Some(target) = goto_target(current, ply) else {
            return false;
        };
        #[allow(clippy::cast_precision_loss)]
        let exact = target as f64 == ply;
        self.cursor.goto(record.record(), target) && exact
    }

    /// `node` に移り、途中の分岐をそのノードに向けて選び直す。棋譜にないノードなら `false` を返す。
    ///
    /// # Errors
    ///
    /// `node` の形が正しくなければ例外を投げる。
    #[wasm_bindgen(js_name = gotoNode)]
    pub fn goto_node(&mut self, record: &JsRecord, node: Ts<NodeId>) -> Result<bool, JsError> {
        let node = from_js(&node)?;
        Ok(self.cursor.goto_node(record.record(), node))
    }

    /// 全部の分岐の選択を、最初の分岐に戻す。
    ///
    /// 今の手が本譜から外れていれば、本譜から分かれる前の手まで戻る。
    #[wasm_bindgen(js_name = resetAllBranchSelection)]
    pub fn reset_all_branch_selection(&mut self, record: &JsRecord) -> bool {
        self.cursor.reset_all_branch_selection(record.record())
    }

    /// 今の手を、同じ局面から指した `index` 番の分岐に替える。番号は 0 から数える。
    ///
    /// その番号の分岐がない場合と、`index` が 0 以上の整数でない場合は、今の手を変えずに `false` を返す。
    #[wasm_bindgen(js_name = switchBranchByIndex)]
    pub fn switch_branch_by_index(&mut self, record: &JsRecord, index: f64) -> bool {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = if index >= 0.0 && index.fract() == 0.0 && index < 9_007_199_254_740_992.0 {
            index as usize
        } else {
            usize::MAX
        };
        self.cursor.switch_branch_by_index(record.record(), index)
    }

    /// しおりの名前が `bookmark` のノードに移る。なければ `false` を返す。
    ///
    /// 途中の分岐は、そのノードに向けて選び直す。同じ名前が複数ある場合は、今の手を優先し、次に `Record.nodes` の順で最初のものにする。
    #[wasm_bindgen(js_name = jumpToBookmark)]
    pub fn jump_to_bookmark(&mut self, record: &JsRecord, bookmark: &str) -> bool {
        self.cursor.jump_to_bookmark(record.record(), bookmark)
    }
}

/// `ply` に対応する手数を返す。`NaN` の場合と、今の手が棋譜にない場合は `None` を返す。
fn goto_target(current: Option<usize>, ply: f64) -> Option<usize> {
    current?;
    if ply.is_nan() {
        return None;
    }
    // `as` は、負の数を 0 に、大きすぎる数を `usize::MAX` にする。
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Some(ply.ceil() as usize)
}

#[cfg(test)]
mod tests {
    use super::goto_target;

    #[test]
    fn goto_rounds_fractions_up_clamps_negatives_to_zero_and_ignores_nan() {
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
