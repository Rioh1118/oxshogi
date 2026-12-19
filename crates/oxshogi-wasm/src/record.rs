//! 版のオブジェクト（JS の `Record`）。`docs/decisions.md` の 1 と「版とカーソルのオブジェクトの形を決めたこと」。
//!
//! 版は変わらない。編集の関数は、版を複製（手の数によらず安い）してから `oxshogi` の編集を呼び、新しい版のオブジェクトを
//! 返す。呼んだ版のオブジェクトの中身は変わらない。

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

/// 棋譜の版。変わらない値で、同一性（`===`）で比べられる。解放は JS の GC に任せる。
///
/// 編集の関数は新しい版を返し、この版は変えない。今の手と分岐の選択は持たず、[`JsRecordCursor`]（JS の `RecordCursor`）が持つ。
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

    // この版を複製して `edit` を当てた、新しい版。
    fn edited(
        &self,
        edit: impl FnOnce(&mut Record) -> Result<(), RecordEditError>,
    ) -> Result<JsRecord, JsError> {
        let mut record = self.record.clone();
        edit(&mut record).map_err(edit_error)?;
        Ok(Self::new(record))
    }

    // この版を複製し、ノード `node` の欄を `write` で書いた、新しい版。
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
    /// 開始局面 `initialSfen`（省くと平手）の、手の無い棋譜。
    ///
    /// # Errors
    ///
    /// `initialSfen` を SFEN として読めないとき。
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
    ///
    /// # Errors
    ///
    /// 見出しを JS の値にできないとき。
    #[wasm_bindgen(getter)]
    pub fn metadata(&self) -> Result<Ts<RecordMetadata>, JsError> {
        to_js(self.record.metadata())
    }

    /// 見出しを `metadata` に替えた新しい版。
    ///
    /// 欄は前から順に入れ直す。同じキーが2つあれば初めの位置に後の値が入り、空の値はそのキーを消す。
    ///
    /// # Errors
    ///
    /// `metadata` を見出しとして読めないとき。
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

    /// 開始局面のノード。
    ///
    /// # Errors
    ///
    /// JS の値にできないとき。
    #[wasm_bindgen(getter)]
    pub fn first(&self) -> Result<Ts<NodeId>, JsError> {
        to_js(&self.record.first().id())
    }

    /// 手を全部消し、開始局面を `initialSfen`（省くと今の開始局面）にした新しい版。
    ///
    /// # Errors
    ///
    /// `initialSfen` を SFEN として読めないとき。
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

    /// ノード `node` の値。この版に無いノードは `undefined`。
    ///
    /// # Errors
    ///
    /// `node` を `NodeId` として読めないとき。
    pub fn node(&self, node: Ts<NodeId>) -> Result<Option<Ts<NodeView>>, JsError> {
        let node = from_js(&node)?;
        self.record
            .node(node)
            .map(|node| to_js(&NodeView::of(node, &mut ElapsedTotals::new(&self.record))))
            .transpose()
    }

    /// 全部のノードの値を、深さ優先で、次の手を兄弟より先にした順に返す。
    ///
    /// # Errors
    ///
    /// JS の値にできないとき。
    #[wasm_bindgen(unchecked_return_type = "NodeView[]")]
    pub fn nodes(&self) -> Result<JsValue, JsError> {
        let mut totals = ElapsedTotals::new(&self.record);
        seq_to_js::<NodeView, _>(
            self.record
                .iter()
                .map(|node| NodeView::of(node, &mut totals)),
        )
    }

    /// ノード `node` の局面の SFEN（手数は 1）。開始局面から指し直す。この版に無いノードは `undefined`。
    ///
    /// # Errors
    ///
    /// `node` を `NodeId` として読めないとき。
    #[wasm_bindgen(js_name = nodeSfen)]
    pub fn node_sfen(&self, node: Ts<NodeId>) -> Result<Option<String>, JsError> {
        Ok(self.record.node(from_js(&node)?).map(|node| node.sfen()))
    }

    /// ノード `node` の手を表示する文字列（`☗７六歩`・`投了` など）。開始局面から指し直す。この版に無いノードは
    /// `undefined`。
    ///
    /// # Errors
    ///
    /// `node` を `NodeId` として読めないとき。
    #[wasm_bindgen(js_name = nodeDisplayText)]
    pub fn node_display_text(&self, node: Ts<NodeId>) -> Result<Option<String>, JsError> {
        Ok(self
            .record
            .node(from_js(&node)?)
            .map(|node| node.display_text()))
    }

    /// ノード `node` の位置（手数と、最初でない分岐の選択）。この版に無いノードは `undefined`。
    ///
    /// # Errors
    ///
    /// `node` を `NodeId` として読めないとき。
    #[wasm_bindgen(js_name = nodePath)]
    pub fn node_path(&self, node: Ts<NodeId>) -> Result<Option<Ts<NodePath>>, JsError> {
        self.record
            .node(from_js(&node)?)
            .map(|node| to_js(&node.path()))
            .transpose()
    }

    /// 位置 `path` のノードを探す。着かなければ、着いた一番深いノードと、進めなかった理由を返す。
    ///
    /// # Errors
    ///
    /// `path` を位置として読めないとき（手数の外の選択、同じ手数の選択が2つ）。
    #[wasm_bindgen(js_name = findNode)]
    pub fn find_node(&self, path: Ts<NodePath>) -> Result<Ts<FoundNode>, JsError> {
        to_js(&FoundNode::of(self.record.find_node(&from_js(&path)?)))
    }

    /// 位置 `path` の局面の SFEN（手数は 1）。
    ///
    /// # Errors
    ///
    /// `path` を位置として読めないとき、位置に着かないとき。
    #[wasm_bindgen(js_name = positionAt)]
    pub fn position_at(&self, path: Ts<NodePath>) -> Result<String, JsError> {
        self.record
            .position_at(&from_js(&path)?)
            .map(|position| position.sfen())
            .map_err(|error| JsError::new(&error.to_string()))
    }

    /// 位置 `path` を通る1本の手順の全部の行（棋譜の一覧）。開始局面から位置までと、位置から先の最初の分岐を末端まで。
    /// 行は、ノードの値・その手の後の局面の SFEN・手を表示する文字列を持つ。開始局面から1度だけ指し直す。
    ///
    /// # Errors
    ///
    /// `path` を位置として読めないとき、位置に着かないとき。
    #[wasm_bindgen(js_name = lineThrough, unchecked_return_type = "LineRowView[]")]
    pub fn line_through(&self, path: Ts<NodePath>) -> Result<JsValue, JsError> {
        let mut totals = ElapsedTotals::new(&self.record);
        let rows = self
            .record
            .line_through(&from_js(&path)?)
            .map_err(|error| JsError::new(&error.to_string()))?;
        seq_to_js::<LineRowView, _>(rows.map(|row| LineRowView::of(&row, &mut totals)))
    }

    /// ノード `node` と、その兄弟（同じ局面から指した別の分岐）の全部の行を、最初の分岐から順に返す。行の形は
    /// `lineThrough` と同じ。開始局面のノードはその1行だけ。分岐点の局面まで開始局面から1度だけ指し直すので、兄弟ごとに
    /// `nodeDisplayText`・`nodeSfen` を呼ぶより速い。この版に無いノードは `undefined`。
    ///
    /// # Errors
    ///
    /// `node` を `NodeId` として読めないとき。
    #[wasm_bindgen(js_name = branchesAt, unchecked_return_type = "LineRowView[] | undefined")]
    pub fn branches_at(&self, node: Ts<NodeId>) -> Result<JsValue, JsError> {
        let Some(rows) = self.record.branches_at(from_js(&node)?) else {
            return Ok(JsValue::UNDEFINED);
        };
        let mut totals = ElapsedTotals::new(&self.record);
        seq_to_js::<LineRowView, _>(rows.map(|row| LineRowView::of(&row, &mut totals)))
    }

    /// `removeNode(node)` で消える手の数。ノード `node` とその後ろの全部の手を数える。開始局面のノードは手でないので
    /// 数えない。この版に無いノードは `undefined`。
    ///
    /// # Errors
    ///
    /// `node` を `NodeId` として読めないとき。
    #[wasm_bindgen(js_name = countSubtree)]
    pub fn count_subtree(&self, node: Ts<NodeId>) -> Result<Option<usize>, JsError> {
        Ok(self.record.count_subtree(from_js(&node)?))
    }

    /// 全部のしおりを、`nodes` の順に、同じ語は1つにして返す。
    #[wasm_bindgen(getter)]
    pub fn bookmarks(&self) -> Vec<String> {
        self.record
            .bookmarks()
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    /// 位置 `path` までの手順の USI の文字列。
    ///
    /// # Errors
    ///
    /// `path`・`options` を位置・`USIFormatOptions` として読めないとき、位置に着かないとき。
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

    /// 今の手（`cursor`）の次に `move` を足し、カーソルをその手へ進めた新しい版。同じ手があれば足さずに進む。
    ///
    /// 足せなければ例外を投げ、カーソルも動かさない。
    ///
    /// # Errors
    ///
    /// 版がカーソルの今のノードを持たないとき、手を今の局面で指せないとき（`options.ignoreValidation` で確認を外せる）。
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

    /// ノード `node` の次に `move` を足した新しい版と、足したノード。カーソルを使わずに木を組む。同じ手があれば
    /// 足さずにそのノードを返す。指せなければ `undefined`。`oxshogi` の `Record::append_after`。
    ///
    /// # Errors
    ///
    /// 引数を読めないとき。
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

    /// 今の手（`cursor`）とその後を消し、カーソルを1手前へ戻した新しい版。
    ///
    /// # Errors
    ///
    /// 版がカーソルの今のノードを持たないとき、今の手が開始局面のとき。
    #[wasm_bindgen(js_name = removeCurrentMove)]
    pub fn remove_current_move(&self, cursor: &mut JsRecordCursor) -> Result<JsRecord, JsError> {
        self.edited(|record| record.remove_current_move(cursor.cursor_mut()))
    }

    /// ノード `node` を次の分岐と入れ替えた新しい版。分岐の選択はノードと一緒に動く。
    /// 今の手を入れ替えるなら `cursor.current` を渡す。
    ///
    /// # Errors
    ///
    /// 版が `node` を持たないとき、次の分岐が無いとき。
    #[wasm_bindgen(js_name = swapWithNextBranch)]
    pub fn swap_with_next_branch(
        &self,
        node: Ts<NodeId>,
        cursor: &mut JsRecordCursor,
    ) -> Result<JsRecord, JsError> {
        let node = from_js(&node)?;
        self.edited(|record| record.swap_with_next_branch(node, cursor.cursor_mut()))
    }

    /// ノード `node` を前の分岐と入れ替えた新しい版。
    ///
    /// # Errors
    ///
    /// 版が `node` を持たないとき、前の分岐が無いとき。
    #[wasm_bindgen(js_name = swapWithPreviousBranch)]
    pub fn swap_with_previous_branch(
        &self,
        node: Ts<NodeId>,
        cursor: &mut JsRecordCursor,
    ) -> Result<JsRecord, JsError> {
        let node = from_js(&node)?;
        self.edited(|record| record.swap_with_previous_branch(node, cursor.cursor_mut()))
    }

    /// ノード `node` の次の手を全部消した新しい版。カーソルは動かさない。
    ///
    /// # Errors
    ///
    /// 版が `node` を持たないとき、次の手が無いとき。
    #[wasm_bindgen(js_name = removeNextMove)]
    pub fn remove_next_move(&self, node: Ts<NodeId>) -> Result<JsRecord, JsError> {
        let node = from_js(&node)?;
        self.edited(|record| record.remove_next_move(node))
    }

    /// ノード `node` とその後ろの手を全部消した新しい版。カーソルは受けず、動かさない。後ろの分岐が1つずつ前へ詰まり、
    /// 本譜の手を消すと次の分岐が本譜になる。開始局面のノードを渡すと、次の手を全部消す（`removeNextMove` と同じ）。
    ///
    /// 消した手の中にいたカーソルは、新しい版に無いノードを指す。そのカーソルは、消す前の版で消したノードの前の
    /// ノードへ動かしておくか、新しい版で作り直す。
    ///
    /// # Errors
    ///
    /// 版が `node` を持たないとき、開始局面のノードで次の手が無いとき。
    #[wasm_bindgen(js_name = removeNode)]
    pub fn remove_node(&self, node: Ts<NodeId>) -> Result<JsRecord, JsError> {
        let node = from_js(&node)?;
        self.edited(|record| record.remove_node(node))
    }

    /// ノード `node` のコメントを `comment` にした新しい版。
    ///
    /// # Errors
    ///
    /// 版が `node` を持たないとき。
    #[wasm_bindgen(js_name = setComment)]
    pub fn set_comment(&self, node: Ts<NodeId>, comment: String) -> Result<JsRecord, JsError> {
        self.with_node(&node, |node| node.set_comment(comment))
    }

    /// ノード `node` のしおりを `bookmark` にした新しい版。
    ///
    /// # Errors
    ///
    /// 版が `node` を持たないとき。
    #[wasm_bindgen(js_name = setBookmark)]
    pub fn set_bookmark(&self, node: Ts<NodeId>, bookmark: String) -> Result<JsRecord, JsError> {
        self.with_node(&node, |node| node.set_bookmark(bookmark))
    }

    /// ノード `node` の消費時間を `elapsedMs` ミリ秒にした新しい版。
    ///
    /// # Errors
    ///
    /// 版が `node` を持たないとき。
    #[wasm_bindgen(js_name = setElapsedMs)]
    pub fn set_elapsed_ms(
        &self,
        node: Ts<NodeId>,
        #[wasm_bindgen(js_name = elapsedMs)] elapsed_ms: f64,
    ) -> Result<JsRecord, JsError> {
        self.with_node(&node, |node| node.set_elapsed_ms(elapsed_ms))
    }

    /// 開始局面が同じ版 `other` の全部の手を、開始局面から合流させた新しい版。カーソルは元の今の手へ戻る。
    ///
    /// # Errors
    ///
    /// 開始局面の SFEN が違うとき、版がカーソルの今のノードを持たないとき。版もカーソルも変えない。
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

    /// 版 `other` の開始局面より後の全部のノードを、今の手（`cursor`）から先へ足した新しい版。開始局面が違っていてもよい。
    /// 指せない手は足さずに数える。
    ///
    /// # Errors
    ///
    /// 版がカーソルの今のノードを持たないとき。版もカーソルも変えない。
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

    /// ノード `node` の利用者のデータを `data` にした新しい版。`undefined` は消す。`null` は値として持つ。
    ///
    /// # Errors
    ///
    /// 版が `node` を持たないとき、`data` を JSON の値にできないとき（関数・`Map`・`BigInt` など）。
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

/// 版と、その版のカーソル。`RecordCursor.getSubtree` と、読んだ棋譜の今の手に使う。
#[wasm_bindgen(js_name = RecordAndCursor)]
pub struct JsRecordAndCursor {
    // 同じ版のオブジェクトを返し続けるため、JS の値で持つ。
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
    /// 版。何度引いても同じオブジェクト。
    #[wasm_bindgen(getter, unchecked_return_type = "Record")]
    pub fn record(&self) -> JsValue {
        self.record.clone()
    }

    /// 版のカーソル。カーソルは書き換わるので、引くたびに新しい写しを返す。
    #[wasm_bindgen(getter)]
    pub fn cursor(&self) -> JsRecordCursor {
        JsRecordCursor::new(self.cursor.clone())
    }
}

/// `Record.merge`・`Record.mergeIntoCurrentPosition` の結果。合流した後の版と、足せた手と飛ばした手の数。
#[wasm_bindgen(js_name = MergedRecord)]
pub struct JsMergedRecord {
    record: JsValue,
    counts: MergeCounts,
}

#[wasm_bindgen(js_class = MergedRecord)]
impl JsMergedRecord {
    /// 合流した後の版。何度引いても同じオブジェクト。
    #[wasm_bindgen(getter, unchecked_return_type = "Record")]
    pub fn record(&self) -> JsValue {
        self.record.clone()
    }

    /// 足せた手の数。
    #[wasm_bindgen(getter, js_name = successCount)]
    pub fn success_count(&self) -> usize {
        self.counts.success_count
    }

    /// 指せずに飛ばした手の数。
    #[wasm_bindgen(getter, js_name = skipCount)]
    pub fn skip_count(&self) -> usize {
        self.counts.skip_count
    }
}

/// `Record.appendAfter` の結果。足した後の版と、足したノード。
#[wasm_bindgen(js_name = AppendedRecord)]
pub struct JsAppendedRecord {
    // 同じ版のオブジェクトを返し続けるため、JS の値で持つ。
    record: JsValue,
    node: Ts<NodeId>,
}

#[wasm_bindgen(js_class = AppendedRecord)]
impl JsAppendedRecord {
    /// 足した後の版。何度引いても同じオブジェクト。
    #[wasm_bindgen(getter, unchecked_return_type = "Record")]
    pub fn record(&self) -> JsValue {
        self.record.clone()
    }

    /// 足したノード（同じ手があれば、そのノード）。
    #[wasm_bindgen(getter)]
    pub fn node(&self) -> Ts<NodeId> {
        self.node.clone()
    }
}
