//! 文字列を受ける入口ごとに、1つの入力を流す関数。panic しないこと（要件 17）を見る2つの検査が同じものを流す。
//! `tests/no_panic.rs`（速い段）と `fuzz/fuzz_targets/`（遅い段）が、`#[path]` でこのファイルを読み込む。
//!
//! 読めた入力は、その値を使う関数にも流す（書き直す、合法手を並べる、指す・戻す）。読めた後の道でも panic しないため。
//! 結果は見ない。

use oxshogi::__private::parse_csa_move;
use oxshogi::{
    detect_declared_encoding, detect_record_format, encode_record_text, export_bod, export_csa,
    export_jkf_string, export_ki2, export_kif, format_csa_evaluation, format_pv,
    format_shogi_gui_evaluation, format_shogi_home_evaluation, import_csa, import_jkf_string,
    import_ki2, import_kif, import_record, import_record_bytes, import_usen, import_usi,
    next_color_from_usi, parse_csa_evaluation, parse_csa_pv, parse_moves, parse_pv,
    parse_shogi_gui_evaluations, parse_shogi_home_evaluations, parse_usi_move, parse_usi_pv, Board,
    Color, CsaExportOptions, CsaV3Encoding, CsaV3Options, DoMoveOption, GameRules, Hand,
    Ki2ExportOptions, KifExportOptions, Move, Piece, PieceType, Position, Record, RecordCursor,
    ReturnCode, Square, TextEncoding, UsiFormatOptions,
};

/// 局面を受ける入口の入力の形。1行目が局面の SFEN で、2行目から後ろが入口に渡す文字列。1行目が SFEN と読めなければ、
/// 平手の開始局面にする。
fn position_and_rest(data: &str) -> (Position, &str) {
    let (first, rest) = data.split_once('\n').unwrap_or((data, ""));
    (Position::from_sfen(first).unwrap_or_default(), rest)
}

/// 新しい JKF の読み手と書き手。読めたら [`read_back`] に流す。
pub fn jkf(data: &str) {
    if let Ok(record) = import_jkf_string(data) {
        read_back(&record);
    }
}

/// KIF の読み手。読めたら [`read_back`] と [`read_comment_evaluations`] に流す。
pub fn kif(data: &str) {
    if let Ok(imported) = import_kif(data) {
        read_back(&imported.record);
        read_comment_evaluations(&imported.record);
    }
}

/// KI2 の読み手。読めたら [`read_back`] と [`read_comment_evaluations`] に流す。
pub fn ki2(data: &str) {
    if let Ok(imported) = import_ki2(data) {
        read_back(&imported.record);
        read_comment_evaluations(&imported.record);
    }
}

/// ノードのコメントを ShogiHome と ShogiGUI の評価値として読み、書き戻し、読み筋を指し手として読む。
fn read_comment_evaluations(record: &Record) {
    for node in record.iter() {
        for evaluation in parse_shogi_home_evaluations(node.comment()) {
            let _ = format_shogi_home_evaluation(&evaluation);
            if let Some(pv) = &evaluation.pv {
                let _ = parse_moves(&node.position(), pv, None);
            }
        }
        for evaluation in parse_shogi_gui_evaluations(node.comment()) {
            let _ = format_shogi_gui_evaluation(&evaluation);
        }
    }
}

/// CSA の読み手。読めたら [`read_back`] に流し、ノードのコメントを `'**` の評価値として読み、書き戻す。
pub fn csa(data: &str) {
    if let Ok(imported) = import_csa(data) {
        read_back(&imported.record);
        for node in imported.record.iter() {
            if let Some(evaluation) = parse_csa_evaluation(node.comment()) {
                let _ = format_csa_evaluation(&evaluation);
                let _ = parse_csa_pv(&node.position(), &evaluation.pv);
            }
        }
    }
}

/// 棋譜の USI の読み手と、次の手番を引く関数。読めたら [`read_back`] に流す。
pub fn usi(data: &str) {
    let _ = next_color_from_usi(data);
    if let Ok(imported) = import_usi(data) {
        read_back(&imported.record);
    }
}

/// USEN の読み手。欄の番号と手数を替えて読み、読めたら今の手から USEN を書き直す。最初の読みは [`read_back`] に流す。
pub fn usen(data: &str) {
    for (branch_index, ply) in [(0, 0), (1, 3), (usize::MAX, usize::MAX)] {
        if let Ok((imported, cursor)) = import_usen(data, branch_index, ply) {
            let _ = cursor.usen(&imported.record);
            if (branch_index, ply) == (0, 0) {
                read_back(&imported.record);
            }
        }
    }
}

/// 形式を判定して読む入口。読めたら [`read_back`] に流す。
pub fn record(data: &str) {
    let _ = detect_record_format(data);
    if let Ok(detected) = import_record(data) {
        read_back(&detected.imported.record);
    }
}

/// 文字列を文字コードのバイト列にする入口。全部の候補の文字コードで書く。書いたバイト列を読む道は [`record_bytes`] が見る。
pub fn encoded_text(data: &str) {
    for encoding in TextEncoding::CANDIDATES {
        let _ = encode_record_text(data, encoding);
    }
}

/// バイト列から文字コードと形式を判定して読む入口。名乗りも引く。読めたら [`read_back`] に流す。
pub fn record_bytes(data: &[u8]) {
    let _ = detect_declared_encoding(data);
    if let Ok((_, detected)) = import_record_bytes(data) {
        read_back(&detected.imported.record);
    }
}

/// CSA の指し手の読み手。入力は [`position_and_rest`] の形。
pub fn csa_move(data: &str) {
    let (position, csa) = position_and_rest(data);
    let _ = parse_csa_move(&position, csa);
}

/// 読めた木の全部のノードで表示の文字列を引き、局面図を書き、そのノードまでの USI を書く。JKF・KIF・KI2・CSA に書いて、
/// 同じ形式で読み直す。末端まで書いた USI も読み直す。今の手で本譜を末端まで進み、分岐の末端（16 まで）へ跳び、
/// 着くたびに千日手と終局を判定する。
fn read_back(record: &Record) {
    let mut cursor = RecordCursor::new(record);
    let judge = |cursor: &RecordCursor| {
        let _ = cursor.perpetual_check();
        let _ = cursor.judge_game_outcome(&GameRules {
            try_rule: true,
            max_moves: std::num::NonZeroUsize::new(256),
        });
    };
    judge(&cursor);
    while cursor.go_forward(record) {
        judge(&cursor);
    }
    let leaves = record.iter().filter(|node| node.next().is_none()).take(16);
    for leaf in leaves {
        cursor.goto_node(record, leaf.id());
        judge(&cursor);
    }
    let every_move = UsiFormatOptions {
        resign: true,
        rep_draw: true,
        draw: true,
        timeout: true,
        interrupt: true,
        win: true,
        all_moves: true,
        ..UsiFormatOptions::default()
    };
    for node in record.iter() {
        let _ = node.display_text();
        let _ = node.time_text();
        let _ = export_bod(node, ReturnCode::CrLf);
        let _ = record.usi_at(&node.path(), &UsiFormatOptions::default());
    }
    let cursor = RecordCursor::new(record);
    if let Some(usi) = cursor.usi_with_options(record, &every_move) {
        let _ = import_usi(&usi);
    }
    if let Some((usen, branch_index)) = cursor.usen(record) {
        let _ = import_usen(&usen, branch_index, 1);
    }
    // 合流と切り出し。自分自身を合流させると全部の手が同じ手へ進み、木の全部のノードを通る。
    let mut merged = record.clone();
    let mut merged_cursor = cursor.clone();
    let _ = merged.merge(&mut merged_cursor, record);
    if let Some(deepest) = record.iter().max_by_key(|node| node.ply()) {
        merged_cursor.goto_node(&merged, deepest.id());
        let _ =
            merged.merge_into_current_position(&mut merged_cursor, record, DoMoveOption::default());
    }
    let _ = cursor.subtree(record);
    let _ = import_jkf_string(&export_jkf_string(record));
    let kif_options = KifExportOptions {
        return_code: ReturnCode::CrLf,
        comment: "コメント".to_owned(),
    };
    let _ = import_kif(&export_kif(record, &kif_options));
    let _ = import_ki2(&export_ki2(record, &Ki2ExportOptions::default()));
    for v3 in [
        None,
        Some(CsaV3Options {
            encoding: CsaV3Encoding::ShiftJis,
            milliseconds: true,
        }),
    ] {
        let csa_options = CsaExportOptions {
            v3,
            ..CsaExportOptions::default()
        };
        let _ = import_csa(&export_csa(record, &csa_options));
    }
}

/// SFEN の局面と、その部品（盤面・持ち駒・駒・升）の読み手。読めた局面では持将棋の点数と入玉宣言を両方の側で判定し、
/// 規則に反した所を並べ、盤の駒を全部駒台へ載せる編集をしてからも並べる。合法手を並べ、全部を指して戻す。
pub fn sfen(data: &str) {
    let _ = Board::is_valid_sfen(data);
    let _ = Hand::parse_sfen(data);
    let _ = Piece::from_sfen(data);
    let Some(position) = Position::from_sfen(data) else {
        return;
    };
    let _ = position.sfen();
    let _ = position.is_checkmate();
    for color in [Color::Black, Color::White] {
        let _ = oxshogi::count_jishogi_point(&position, color);
        for rule in [
            oxshogi::JishogiDeclarationRule::General24,
            oxshogi::JishogiDeclarationRule::General27,
        ] {
            let _ = oxshogi::judge_jishogi_declaration(rule, &position, color);
        }
    }
    let _ = position.list_rule_violations();
    let mut edited = position.clone();
    for from in position.board().list_non_empty_squares() {
        let _ = edited.edit(oxshogi::PositionChange {
            edit_move: Some(oxshogi::EditMove {
                from: oxshogi::EditFrom::Square(from),
                to: oxshogi::EditTo::Hand(Color::White),
            }),
            rotate: Some(from),
        });
    }
    let _ = edited.list_rule_violations();
    let mut walked = position.clone();
    for played in position.list_legal_moves() {
        let _ = walked.do_move(played, DoMoveOption::default());
        walked.undo_move(played);
    }
}

/// USI の指し手の読み手。入力は [`position_and_rest`] の形。作れた手は、確認せずに指して戻す。
pub fn usi_move(data: &str) {
    let (position, usi) = position_and_rest(data);
    let _ = parse_usi_move(usi);
    let _ = Square::from_usi(usi);
    let Some(created) = position.create_move_by_usi(usi) else {
        return;
    };
    let _ = position.is_valid_move(created);
    let _ = position.is_pawn_drop_mate(created);
    let mut forced = position;
    if forced.do_move(
        created,
        DoMoveOption {
            ignore_validation: true,
        },
    ) {
        forced.undo_move(created);
    }
}

/// 指し手の並びの文字列の読み手（`parse_moves`）。入力は [`position_and_rest`] の形で、残りの1行目は直前の手の USI
/// （読めなければ直前の手は無し）、2行目から後ろが読む文字列。1手目の `同` は直前の手の移動先だけを使うので、
/// 駒の種類と手番は決めた値にする。
pub fn text_moves(data: &str) {
    let (position, rest) = position_and_rest(data);
    let (last, text) = rest.split_once('\n').unwrap_or((rest, ""));
    let last_move = parse_usi_move(last).map(|(from, to, promote)| {
        Move::new(from, to, promote, Color::Black, PieceType::Pawn, None)
    });
    let _ = parse_moves(&position, text, last_move);
}

/// 読み筋の読み手と書き手。入力は [`position_and_rest`] の形で、残りを、空白で区切った USI の読み筋と、日本語の読み筋の
/// 両方として読む。読めた手を日本語の読み筋に書く。
pub fn pv(data: &str) {
    let (position, rest) = position_and_rest(data);
    let (usi_pv, _) = parse_usi_pv(&position, rest.split(' '));
    let _ = format_pv(&position, &usi_pv);
    let _ = format_pv(&position, &parse_pv(&position, rest));
}
