//! JavaScript の `Record`。

use oxshogi::{
    DoMoveOption, ElapsedTotals, MergeCounts, MoveOrSpecialMove, NodeId, NodePath, Position,
    Record, RecordCursor, RecordEditError, RecordMetadata, UsiFormatOptions,
};
use tsify::Ts;
use wasm_bindgen::prelude::{wasm_bindgen, JsError, JsValue};

use crate::cursor::JsRecordCursor;
use crate::values::{
    from_js, json_from_js, metadata_from_js, seq_to_js, to_js, FoundNode, LineRowView, NodeView,
};

/// 開始局面、見出し、指し手の木の組。
///
/// このオブジェクトは変わらず、`===` で比べられる。編集する関数は、編集した新しい棋譜を返す。今の手と分岐の選択は `RecordCursor` が持つ。
#[wasm_bindgen(js_name = Record)]
pub struct JsRecord {
    record: Record,
}

impl JsRecord {
    pub(crate) fn new(record: Record) -> Self {
        Self { record }
    }

    pub(crate) fn record(&self) -> &Record {
        &self.record
    }

    fn edited(
        &self,
        edit: impl FnOnce(&mut Record) -> Result<(), RecordEditError>,
    ) -> Result<JsRecord, JsError> {
        let mut record = self.record.clone();
        edit(&mut record).map_err(edit_error)?;
        Ok(Self::new(record))
    }

    fn with_node(
        &self,
        node: &Ts<NodeId>,
        write: impl FnOnce(&mut oxshogi::NodeMut<'_>),
    ) -> Result<JsRecord, JsError> {
        let node = from_js(node)?;
        self.edited(|record| {
            let mut node = record.node_mut(node).ok_or(RecordEditError::NodeNotFound)?;
            write(&mut node);
            Ok(())
        })
    }
}

pub(crate) fn edit_error(error: RecordEditError) -> JsError {
    JsError::new(&error.to_string())
}

pub(crate) fn position_from_sfen(sfen: &str) -> Result<Position, JsError> {
    Position::from_sfen(sfen).ok_or_else(|| JsError::new(&format!("SFEN として読めない: {sfen:?}")))
}

fn do_move_option(options: Option<Ts<DoMoveOption>>) -> Result<DoMoveOption, JsError> {
    options.map_or(Ok(DoMoveOption::default()), |options| from_js(&options))
}

#[wasm_bindgen(js_class = Record)]
impl JsRecord {
    /// 開始局面だけを持つ棋譜を作る。`initialSfen` を省くと平手になる。
    ///
    /// # Errors
    ///
    /// `initialSfen` を読めなければ例外を投げる。
    #[wasm_bindgen(constructor)]
    pub fn constructor(
        #[wasm_bindgen(js_name = initialSfen)] initial_sfen: Option<String>,
    ) -> Result<JsRecord, JsError> {
        let position = match initial_sfen {
            Some(sfen) => position_from_sfen(&sfen)?,
            None => Position::new(),
        };
        Ok(Self::new(Record::new(position)))
    }

    /// 見出し。
    #[wasm_bindgen(getter)]
    pub fn metadata(&self) -> Result<Ts<RecordMetadata>, JsError> {
        to_js(self.record.metadata())
    }

    /// 見出しを置き換えた棋譜を返す。
    ///
    /// 同じキーが2つあれば、最初の位置に最後の値を入れる。値が空の文字列のキーは削除する。
    ///
    /// # Errors
    ///
    /// `metadata` の形が正しくなければ例外を投げる。
    #[wasm_bindgen(js_name = setMetadata)]
    pub fn set_metadata(&self, metadata: Ts<RecordMetadata>) -> Result<JsRecord, JsError> {
        let metadata = metadata_from_js(&metadata)?;
        let mut record = self.record.clone();
        record.set_metadata(metadata);
        Ok(Self::new(record))
    }

    /// 開始局面の SFEN。
    #[wasm_bindgen(getter, js_name = initialSfen)]
    pub fn initial_sfen(&self) -> String {
        self.record.initial_position().sfen()
    }

    /// 開始局面を表す、最初のノードの識別子。
    #[wasm_bindgen(getter)]
    pub fn first(&self) -> Result<Ts<NodeId>, JsError> {
        to_js(&self.record.first().id())
    }

    /// 見出しと全部の指し手を削除した棋譜を返す。`initialSfen` を渡すと、開始局面も置き換える。
    ///
    /// # Errors
    ///
    /// `initialSfen` を読めなければ例外を投げる。
    pub fn clear(
        &self,
        #[wasm_bindgen(js_name = initialSfen)] initial_sfen: Option<String>,
    ) -> Result<JsRecord, JsError> {
        let position = initial_sfen
            .as_deref()
            .map(position_from_sfen)
            .transpose()?;
        let mut record = self.record.clone();
        record.clear(position);
        Ok(Self::new(record))
    }

    /// ノードの内容を返す。この棋譜になければ `undefined` を返す。
    ///
    /// # Errors
    ///
    /// `node` の形が正しくなければ例外を投げる。
    pub fn node(&self, node: Ts<NodeId>) -> Result<Option<Ts<NodeView>>, JsError> {
        let node = from_js(&node)?;
        self.record
            .node(node)
            .map(|node| to_js(&NodeView::of(node, &mut ElapsedTotals::new(&self.record))))
            .transpose()
    }

    /// 全部のノードを、最初のノードから深さ優先で返す。分岐は番号の順にたどる。
    #[wasm_bindgen(unchecked_return_type = "NodeView[]")]
    pub fn nodes(&self) -> Result<JsValue, JsError> {
        let mut totals = ElapsedTotals::new(&self.record);
        seq_to_js::<NodeView, _>(
            self.record
                .iter()
                .map(|node| NodeView::of(node, &mut totals)),
        )
    }

    /// ノードの手を指した後の局面の SFEN を返す。手数の欄は 1 になる。この棋譜になければ `undefined` を返す。
    ///
    /// 開始局面から指し直すため、多くのノードの局面が必要なら `lineThrough` を使う。
    ///
    /// # Errors
    ///
    /// `node` の形が正しくなければ例外を投げる。
    #[wasm_bindgen(js_name = nodeSfen)]
    pub fn node_sfen(&self, node: Ts<NodeId>) -> Result<Option<String>, JsError> {
        Ok(self.record.node(from_js(&node)?).map(|node| node.sfen()))
    }

    /// ノードの手の日本語の表記（`☗７六歩`、`投了`）を返す。この棋譜になければ `undefined` を返す。
    ///
    /// 開始局面から指し直すため、多くのノードの表記が必要なら `lineThrough` を使う。
    ///
    /// # Errors
    ///
    /// `node` の形が正しくなければ例外を投げる。
    #[wasm_bindgen(js_name = nodeDisplayText)]
    pub fn node_display_text(&self, node: Ts<NodeId>) -> Result<Option<String>, JsError> {
        Ok(self
            .record
            .node(from_js(&node)?)
            .map(|node| node.display_text()))
    }

    /// ノードの位置を返す。この棋譜になければ `undefined` を返す。
    ///
    /// # Errors
    ///
    /// `node` の形が正しくなければ例外を投げる。
    #[wasm_bindgen(js_name = nodePath)]
    pub fn node_path(&self, node: Ts<NodeId>) -> Result<Option<Ts<NodePath>>, JsError> {
        self.record
            .node(from_js(&node)?)
            .map(|node| to_js(&node.path()))
            .transpose()
    }

    /// 位置のノードを探す。なければ、位置に沿って進めた最後のノードと、進めなくなった理由を返す。
    ///
    /// # Errors
    ///
    /// `path` が位置として正しくなければ例外を投げる。分岐の選択の手数が範囲の外にある場合と、重複する場合を含む。
    #[wasm_bindgen(js_name = findNode)]
    pub fn find_node(&self, path: Ts<NodePath>) -> Result<Ts<FoundNode>, JsError> {
        to_js(&FoundNode::of(self.record.find_node(&from_js(&path)?)))
    }

    /// 位置の局面の SFEN を返す。手数の欄は 1 になる。
    ///
    /// # Errors
    ///
    /// `path` が位置として正しくない場合と、位置のノードがない場合に例外を投げる。
    #[wasm_bindgen(js_name = positionAt)]
    pub fn position_at(&self, path: Ts<NodePath>) -> Result<String, JsError> {
        self.record
            .position_at(&from_js(&path)?)
            .map(|position| position.sfen())
            .map_err(|error| JsError::new(&error.to_string()))
    }

    /// 位置を通る手順を、開始局面から末端まで1行ずつ返す。位置より後は、最初の分岐をたどる。
    ///
    /// # Errors
    ///
    /// `path` が位置として正しくない場合と、位置のノードがない場合に例外を投げる。
    #[wasm_bindgen(js_name = lineThrough, unchecked_return_type = "LineRowView[]")]
    pub fn line_through(&self, path: Ts<NodePath>) -> Result<JsValue, JsError> {
        let mut totals = ElapsedTotals::new(&self.record);
        let rows = self
            .record
            .line_through(&from_js(&path)?)
            .map_err(|error| JsError::new(&error.to_string()))?;
        seq_to_js::<LineRowView, _>(rows.map(|row| LineRowView::of(&row, &mut totals)))
    }

    /// `node` と同じ局面から指した全部の手を、`node` も含めて分岐の番号の順に返す。この棋譜になければ `undefined` を返す。
    ///
    /// 局面と表記が必要な場合は、分岐ごとに `nodeSfen` と `nodeDisplayText` を呼ぶより速い。
    ///
    /// # Errors
    ///
    /// `node` の形が正しくなければ例外を投げる。
    #[wasm_bindgen(js_name = branchesAt, unchecked_return_type = "LineRowView[] | undefined")]
    pub fn branches_at(&self, node: Ts<NodeId>) -> Result<JsValue, JsError> {
        let Some(rows) = self.record.branches_at(from_js(&node)?) else {
            return Ok(JsValue::UNDEFINED);
        };
        let mut totals = ElapsedTotals::new(&self.record);
        seq_to_js::<LineRowView, _>(rows.map(|row| LineRowView::of(&row, &mut totals)))
    }

    /// `removeNode` が削除する手の数を返す。この棋譜になければ `undefined` を返す。
    ///
    /// # Errors
    ///
    /// `node` の形が正しくなければ例外を投げる。
    #[wasm_bindgen(js_name = countSubtree)]
    pub fn count_subtree(&self, node: Ts<NodeId>) -> Result<Option<usize>, JsError> {
        Ok(self.record.count_subtree(from_js(&node)?))
    }

    /// しおりの名前。`nodes` の順に、重複なく並ぶ。
    #[wasm_bindgen(getter)]
    pub fn bookmarks(&self) -> Vec<String> {
        self.record
            .bookmarks()
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    /// 開始局面から位置までを USI の `position` にする。
    ///
    /// `options.allMoves` が `true` なら、最初の分岐をたどって末端まで書く。
    ///
    /// # Errors
    ///
    /// `path` が位置として正しくない場合、位置のノードがない場合、`options` の形が正しくない場合に例外を投げる。
    #[wasm_bindgen(js_name = usiAt)]
    pub fn usi_at(
        &self,
        path: Ts<NodePath>,
        options: Option<Ts<UsiFormatOptions>>,
    ) -> Result<String, JsError> {
        let options =
            options.map_or(Ok(UsiFormatOptions::default()), |options| from_js(&options))?;
        self.record
            .usi_at(&from_js(&path)?, &options)
            .map_err(|error| JsError::new(&error.to_string()))
    }

    /// 今の手の次に手を加えた棋譜を返す。カーソルは加えた手に進み、その分岐を選ぶ。
    ///
    /// 同じ手が既にあれば、加えずに進む。今の手が特殊な指し手なら、その前のノードの次に加える。
    /// `options.ignoreValidation` が `true` なら、合法手かどうかを検査しない。
    ///
    /// # Errors
    ///
    /// 今の手がこの棋譜にない場合、指せない手の場合、引数の形が正しくない場合に例外を投げる。カーソルは動かない。
    pub fn append(
        &self,
        cursor: &mut JsRecordCursor,
        #[wasm_bindgen(js_name = move)] played: Ts<MoveOrSpecialMove>,
        options: Option<Ts<DoMoveOption>>,
    ) -> Result<JsRecord, JsError> {
        let played = from_js(&played)?;
        let options = do_move_option(options)?;
        self.edited(|record| record.append(cursor.cursor_mut(), played, options))
    }

    /// `node` の次に手を加え、加えた棋譜とノードを返す。カーソルは使わない。
    ///
    /// 同じ手が既にあれば、加えずにそのノードを返す。`node` が特殊な指し手なら、その前のノードの次に加える。
    /// `node` がこの棋譜にない場合と、指せない手の場合は `undefined` を返す。
    ///
    /// # Errors
    ///
    /// 引数の形が正しくなければ例外を投げる。
    #[wasm_bindgen(js_name = appendAfter)]
    pub fn append_after(
        &self,
        node: Ts<NodeId>,
        #[wasm_bindgen(js_name = move)] played: Ts<MoveOrSpecialMove>,
        options: Option<Ts<DoMoveOption>>,
    ) -> Result<Option<JsAppendedRecord>, JsError> {
        let node = from_js(&node)?;
        let played = from_js(&played)?;
        let options = do_move_option(options)?;
        let mut record = self.record.clone();
        let Some(appended) = record.append_after(node, played, options) else {
            return Ok(None);
        };
        Ok(Some(JsAppendedRecord {
            record: Self::new(record).into(),
            node: to_js(&appended)?,
        }))
    }

    /// 今の手と、その後の手を全部削除した棋譜を返す。カーソルは1手戻る。
    ///
    /// 今の手が最初のノードなら、後の手だけを削除する。
    ///
    /// # Errors
    ///
    /// 今の手がこの棋譜にない場合と、最初のノードの後に手がない場合に例外を投げる。
    #[wasm_bindgen(js_name = removeCurrentMove)]
    pub fn remove_current_move(&self, cursor: &mut JsRecordCursor) -> Result<JsRecord, JsError> {
        self.edited(|record| record.remove_current_move(cursor.cursor_mut()))
    }

    /// `node` と、次の分岐の順序を入れ替えた棋譜を返す。カーソルの今の手と、選んでいる分岐は変わらない。
    /// 今の手を入れ替えるには、`cursor.current` を渡す。
    ///
    /// # Errors
    ///
    /// `node` がこの棋譜にない場合と、次の分岐がない場合に例外を投げる。
    #[wasm_bindgen(js_name = swapWithNextBranch)]
    pub fn swap_with_next_branch(
        &self,
        node: Ts<NodeId>,
        cursor: &mut JsRecordCursor,
    ) -> Result<JsRecord, JsError> {
        let node = from_js(&node)?;
        self.edited(|record| record.swap_with_next_branch(node, cursor.cursor_mut()))
    }

    /// `node` と、前の分岐の順序を入れ替えた棋譜を返す。カーソルの今の手と、選んでいる分岐は変わらない。
    ///
    /// # Errors
    ///
    /// `node` がこの棋譜にない場合と、前の分岐がない場合に例外を投げる。
    #[wasm_bindgen(js_name = swapWithPreviousBranch)]
    pub fn swap_with_previous_branch(
        &self,
        node: Ts<NodeId>,
        cursor: &mut JsRecordCursor,
    ) -> Result<JsRecord, JsError> {
        let node = from_js(&node)?;
        self.edited(|record| record.swap_with_previous_branch(node, cursor.cursor_mut()))
    }

    /// `node` の後の手を、全部の分岐について削除した棋譜を返す。
    ///
    /// カーソルの今の手が削除した手に含まれる場合は、返された棋譜から `RecordCursor` を作り直す。
    ///
    /// # Errors
    ///
    /// `node` がこの棋譜にない場合と、後の手がない場合に例外を投げる。
    #[wasm_bindgen(js_name = removeNextMove)]
    pub fn remove_next_move(&self, node: Ts<NodeId>) -> Result<JsRecord, JsError> {
        let node = from_js(&node)?;
        self.edited(|record| record.remove_next_move(node))
    }

    /// `node` と、その後の手を全部削除した棋譜を返す。
    ///
    /// 本譜の手を削除すると、次の分岐が本譜になる。`node` が最初のノードなら、後の手だけを削除する。
    /// カーソルの今の手が削除した手に含まれる場合は、返された棋譜から `RecordCursor` を作り直す。
    ///
    /// # Errors
    ///
    /// `node` がこの棋譜にない場合と、最初のノードの後に手がない場合に例外を投げる。
    #[wasm_bindgen(js_name = removeNode)]
    pub fn remove_node(&self, node: Ts<NodeId>) -> Result<JsRecord, JsError> {
        let node = from_js(&node)?;
        self.edited(|record| record.remove_node(node))
    }

    /// ノードのコメントを変更した棋譜を返す。
    ///
    /// # Errors
    ///
    /// `node` がこの棋譜になければ例外を投げる。
    #[wasm_bindgen(js_name = setComment)]
    pub fn set_comment(&self, node: Ts<NodeId>, comment: String) -> Result<JsRecord, JsError> {
        self.with_node(&node, |node| node.set_comment(comment))
    }

    /// ノードのしおりの名前を変更した棋譜を返す。空の文字列は、しおりがないことを表す。
    ///
    /// # Errors
    ///
    /// `node` がこの棋譜になければ例外を投げる。
    #[wasm_bindgen(js_name = setBookmark)]
    pub fn set_bookmark(&self, node: Ts<NodeId>, bookmark: String) -> Result<JsRecord, JsError> {
        self.with_node(&node, |node| node.set_bookmark(bookmark))
    }

    /// ノードの消費時間（ミリ秒）を変更した棋譜を返す。
    ///
    /// # Errors
    ///
    /// `node` がこの棋譜になければ例外を投げる。
    #[wasm_bindgen(js_name = setElapsedMs)]
    pub fn set_elapsed_ms(
        &self,
        node: Ts<NodeId>,
        #[wasm_bindgen(js_name = elapsedMs)] elapsed_ms: f64,
    ) -> Result<JsRecord, JsError> {
        self.with_node(&node, |node| node.set_elapsed_ms(elapsed_ms))
    }

    /// 開始局面が同じ棋譜 `other` の手を加えた棋譜を返す。カーソルの今の手は変わらない。
    ///
    /// 同じ手があれば、消費時間、コメント、しおり、利用者のデータのうち、この棋譜にないものだけを写す。
    /// 指せない手は、その後の手とともに飛ばす。
    ///
    /// # Errors
    ///
    /// 開始局面が異なる場合と、今の手がこの棋譜にない場合に例外を投げる。
    pub fn merge(
        &self,
        cursor: &mut JsRecordCursor,
        other: &JsRecord,
    ) -> Result<JsMergedRecord, JsError> {
        let mut record = self.record.clone();
        let mut moved = cursor.cursor_mut().clone();
        let counts = record
            .merge(&mut moved, &other.record)
            .map_err(|error| JsError::new(&error.to_string()))?;
        *cursor.cursor_mut() = moved;
        Ok(JsMergedRecord {
            record: Self::new(record).into(),
            counts,
        })
    }

    /// 別の棋譜 `other` の手を、今の手の後に加えた棋譜を返す。カーソルの今の手は変わらない。
    ///
    /// 開始局面が同じかどうかは検査しない。それ以外は `merge` と同じ。
    ///
    /// # Errors
    ///
    /// 今の手がこの棋譜にない場合と、`options` の形が正しくない場合に例外を投げる。
    #[wasm_bindgen(js_name = mergeIntoCurrentPosition)]
    pub fn merge_into_current_position(
        &self,
        cursor: &mut JsRecordCursor,
        other: &JsRecord,
        options: Option<Ts<DoMoveOption>>,
    ) -> Result<JsMergedRecord, JsError> {
        let options = do_move_option(options)?;
        let mut record = self.record.clone();
        let mut moved = cursor.cursor_mut().clone();
        let counts = record
            .merge_into_current_position(&mut moved, &other.record, options)
            .map_err(edit_error)?;
        *cursor.cursor_mut() = moved;
        Ok(JsMergedRecord {
            record: Self::new(record).into(),
            counts,
        })
    }

    /// ノードに付ける利用者のデータを変更した棋譜を返す。`undefined` を渡すと削除する。`null` は値として扱う。
    ///
    /// # Errors
    ///
    /// `node` がこの棋譜にない場合と、`data` が JSON で表せない場合に例外を投げる。関数、`Map`、`BigInt`、`NaN` は JSON で表せない。
    #[wasm_bindgen(js_name = setCustomData)]
    pub fn set_custom_data(
        &self,
        node: Ts<NodeId>,
        #[wasm_bindgen(unchecked_param_type = "unknown")] data: JsValue,
    ) -> Result<JsRecord, JsError> {
        let data = json_from_js(data)?;
        self.with_node(&node, |node| node.set_custom_data(data))
    }
}

/// 棋譜と、そのカーソル。
#[wasm_bindgen(js_name = RecordAndCursor)]
pub struct JsRecordAndCursor {
    record: JsValue,
    cursor: RecordCursor,
}

impl JsRecordAndCursor {
    pub(crate) fn new(record: Record, cursor: RecordCursor) -> Self {
        Self {
            record: JsRecord::new(record).into(),
            cursor,
        }
    }
}

#[wasm_bindgen(js_class = RecordAndCursor)]
impl JsRecordAndCursor {
    /// 棋譜。何度取得しても、同じオブジェクトを返す。
    #[wasm_bindgen(getter, unchecked_return_type = "Record")]
    pub fn record(&self) -> JsValue {
        self.record.clone()
    }

    /// カーソル。取得するたびに、新しいカーソルを返す。
    #[wasm_bindgen(getter)]
    pub fn cursor(&self) -> JsRecordCursor {
        JsRecordCursor::new(self.cursor.clone())
    }
}

/// `Record.merge` と `Record.mergeIntoCurrentPosition` の結果。
#[wasm_bindgen(js_name = MergedRecord)]
pub struct JsMergedRecord {
    record: JsValue,
    counts: MergeCounts,
}

#[wasm_bindgen(js_class = MergedRecord)]
impl JsMergedRecord {
    /// 手を加えた棋譜。何度取得しても、同じオブジェクトを返す。
    #[wasm_bindgen(getter, unchecked_return_type = "Record")]
    pub fn record(&self) -> JsValue {
        self.record.clone()
    }

    /// 棋譜に加えた手と、既に同じ手があった手の数。
    #[wasm_bindgen(getter, js_name = successCount)]
    pub fn success_count(&self) -> usize {
        self.counts.success_count
    }

    /// 指せないために加えなかった手と、その後の手の数。
    #[wasm_bindgen(getter, js_name = skipCount)]
    pub fn skip_count(&self) -> usize {
        self.counts.skip_count
    }
}

/// `Record.appendAfter` の結果。
#[wasm_bindgen(js_name = AppendedRecord)]
pub struct JsAppendedRecord {
    record: JsValue,
    node: Ts<NodeId>,
}

#[wasm_bindgen(js_class = AppendedRecord)]
impl JsAppendedRecord {
    /// 手を加えた棋譜。何度取得しても、同じオブジェクトを返す。
    #[wasm_bindgen(getter, unchecked_return_type = "Record")]
    pub fn record(&self) -> JsValue {
        self.record.clone()
    }

    /// 加えたノードの識別子。同じ手が既にあれば、そのノードの識別子。
    #[wasm_bindgen(getter)]
    pub fn node(&self) -> Ts<NodeId> {
        self.node.clone()
    }
}
