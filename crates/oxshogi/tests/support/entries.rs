//! 公開の関数に入力を渡し、panic しないことを調べる処理（要件 17）。
//!
//! `tests/no_panic.rs` と `fuzz/fuzz_targets/` が `#[path]` で読み込む。
//! 読めた値は、書き出しや局面の計算にも使う。結果が正しいかどうかは検査しない。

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

/// 1行目を SFEN として読み、局面と残りの文字列を返す。SFEN として読めなければ平手にする。
fn position_and_rest(data: &str) -> (Position, &str) {
    let (first, rest) = data.split_once('\n').unwrap_or((data, ""));
    (Position::from_sfen(first).unwrap_or_default(), rest)
}

pub fn jkf(data: &str) {
    if let Ok(record) = import_jkf_string(data) {
        read_back(&record);
    }
}

pub fn kif(data: &str) {
    if let Ok(imported) = import_kif(data) {
        read_back(&imported.record);
        read_comment_evaluations(&imported.record);
    }
}

pub fn ki2(data: &str) {
    if let Ok(imported) = import_ki2(data) {
        read_back(&imported.record);
        read_comment_evaluations(&imported.record);
    }
}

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

pub fn usi(data: &str) {
    let _ = next_color_from_usi(data);
    if let Ok(imported) = import_usi(data) {
        read_back(&imported.record);
    }
}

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

pub fn record(data: &str) {
    let _ = detect_record_format(data);
    if let Ok(detected) = import_record(data) {
        read_back(&detected.imported.record);
    }
}

pub fn encoded_text(data: &str) {
    for encoding in TextEncoding::CANDIDATES {
        let _ = encode_record_text(data, encoding);
    }
}

pub fn record_bytes(data: &[u8]) {
    let _ = detect_declared_encoding(data);
    if let Ok((_, detected)) = import_record_bytes(data) {
        read_back(&detected.imported.record);
    }
}

pub fn csa_move(data: &str) {
    let (position, csa) = position_and_rest(data);
    let _ = parse_csa_move(&position, csa);
}

/// 棋譜を全部の形式で書いて読み直し、全部のノードの値を求め、カーソルで分岐を移動して終局を判定する。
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
    // 自分自身と合流させると、全部の手が既にある手になる。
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

/// 2行目が直前の手の USI、3行目以降が指し手の表記。
///
/// 直前の手は移動先だけを使うため、駒の種類と手番は決めた値にする。
pub fn text_moves(data: &str) {
    let (position, rest) = position_and_rest(data);
    let (last, text) = rest.split_once('\n').unwrap_or((rest, ""));
    let last_move = parse_usi_move(last).map(|(from, to, promote)| {
        Move::new(from, to, promote, Color::Black, PieceType::Pawn, None)
    });
    let _ = parse_moves(&position, text, last_move);
}

/// 2行目以降を、USI の読み筋と日本語の読み筋の両方として読む。
pub fn pv(data: &str) {
    let (position, rest) = position_and_rest(data);
    let (usi_pv, _) = parse_usi_pv(&position, rest.split(' '));
    let _ = format_pv(&position, &usi_pv);
    let _ = format_pv(&position, &parse_pv(&position, rest));
}
