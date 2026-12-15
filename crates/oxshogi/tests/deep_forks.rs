//! 分岐の入れ子が深い木のテスト。分岐の中に分岐を 10,000 段入れた木で、JKF の読み書きと木を辿る関数が、
//! 入れ子の深さで再帰せずに動くことを見る（要件 17）。`wasm32` のテスト（`scripts/test-wasm32.sh`）でも走り、
//! 1MB のスタックで溢れないことを見る。

use oxshogi::{
    export_jkf, export_jkf_string, import_jkf_string, DoMoveOption, NodeId, Position, Record,
    RecordCursor,
};

const DEPTH: usize = 10_000;

/// 分岐の中に分岐を `depth` 段入れた木と、一番深いノード。
///
/// 各手数で、1つ目の子は端の歩の手で終わり、2つ目の子（分岐）が飛車を横に往復して続く。JKF では、分岐の手順の2つ目の
/// 要素が次の分岐を持ち、分岐1段が入れ子1段になる。カーソルで足す（`append_after` は分岐へ戻るたびにルートから指し直す）。
fn nested_forks(depth: usize) -> (Record, NodeId) {
    let mut record = Record::new(Position::new());
    let mut cursor = RecordCursor::new(&record);
    for ply in 0..depth {
        let (ending, continuing) = match ply % 4 {
            0 => ("1g1f", "2h3h"),
            1 => ("9c9d", "8b7b"),
            2 => ("1g1f", "3h2h"),
            _ => ("9c9d", "7b8b"),
        };
        for (usi_move, last) in [(ending, false), (continuing, true)] {
            let played = cursor
                .position()
                .create_move_by_usi(usi_move)
                .expect("端の歩と飛車は動ける");
            record
                .append(&mut cursor, played, DoMoveOption::default())
                .expect("手を足せる");
            if !last {
                assert!(cursor.go_back(&record));
            }
        }
    }
    (record, cursor.current())
}

#[test]
fn a_tree_with_forks_nested_ten_thousand_deep_reads_back_from_its_jkf() {
    let (record, deepest) = nested_forks(DEPTH);
    let once = export_jkf_string(&record);
    let back = import_jkf_string(&once).expect("書いた JKF は読める");
    assert_eq!(export_jkf_string(&back), once);

    let path = record.node(deepest).expect("一番深いノード").path();
    let read = back.find_node(&path).expect("読んだ木にも同じ位置がある");
    assert_eq!(read.ply(), DEPTH);
    assert_eq!(
        read.position().sfen(),
        record
            .node(deepest)
            .expect("一番深いノード")
            .position()
            .sfen()
    );
}

#[test]
fn the_nodes_of_a_tree_with_forks_nested_ten_thousand_deep_are_walked() {
    let (record, deepest) = nested_forks(DEPTH);
    assert_eq!(record.iter().count(), 2 * DEPTH + 1);

    let node = record.node(deepest).expect("一番深いノード");
    let path = node.path();
    assert_eq!(path.selections().len(), DEPTH);
    assert_eq!(record.find_node(&path).expect("位置に着く").id(), deepest);
    let position = record.position_at(&path).expect("位置の局面を引ける");
    assert_eq!(position.sfen(), node.position().sfen());
    assert_eq!(
        record.line_through(&path).expect("位置を通る手順").count(),
        DEPTH + 1
    );

    let mut cursor = RecordCursor::new(&record);
    assert!(cursor.goto_node(&record, deepest));
    assert_eq!(cursor.position().sfen(), position.sfen());

    let copy = record.clone();
    drop(record);
    assert_eq!(copy.iter().count(), 2 * DEPTH + 1);
}

#[test]
fn a_jkf_value_with_forks_nested_ten_thousand_deep_is_copied_compared_shown_and_dropped() {
    let (record, _) = nested_forks(DEPTH);
    let jkf = export_jkf(&record);
    let copy = jkf.clone();
    assert_eq!(copy, jkf);
    assert!(format!("{jkf:?}").ends_with("}] }"));
    drop(copy);
    drop(jkf);
}
