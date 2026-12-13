//! 1本の手順の全行を引く問い合わせ（`Record::line_through`）のベンチマーク。Issue #5 と #13 の完了の条件の1つ。
//!
//! 全行の局面と、全行の表示の文字列（`LineRow::display_text`）が手数に比例することを、手数を 10 倍ずつ変えて見る。
//! 比べる相手として、行ごとに位置の局面を引く形（`Record::position_at` を行の数だけ呼ぶ）と、行ごとにノードの表示の
//! 文字列を引く形（`Node::display_text` を行の数だけ呼ぶ）も測る。どちらも手数の2乗になる。
//! 時間は機械で揺れるので、閾値で落とさない。数字は `cargo bench -p oxshogi --bench line` で見る。

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
use oxshogi::{DoMoveOption, NodePath, Position, Record};
use std::hint::black_box;

const UNCHECKED: DoMoveOption = DoMoveOption {
    ignore_validation: true,
};

// 玉を行き来させる手を `count` 手続けた、分岐の無い棋譜と、末端の位置。
fn long_record(count: usize) -> (Record, NodePath) {
    let mut record = Record::default();
    let mut position = Position::new();
    let mut last = record.first().id();
    for usi in ["5i4h", "5a4b", "4h5i", "4b5a"].iter().cycle().take(count) {
        let played = position.create_move_by_usi(usi).expect("玉の移動を作れる");
        position.do_move(played, UNCHECKED);
        last = record
            .append_after(last, played, UNCHECKED)
            .expect("玉の移動を足せる");
    }
    let end = record.node(last).expect("足したノード").path();
    (record, end)
}

fn line(c: &mut Criterion) {
    let mut group = c.benchmark_group("line_through");
    for count in [100, 1_000, 10_000] {
        let (record, end) = long_record(count);
        group.bench_with_input(BenchmarkId::from_parameter(count), &end, |b, end| {
            b.iter(|| {
                record
                    .line_through(black_box(end))
                    .expect("末端に着く")
                    .for_each(|row| {
                        black_box(row);
                    })
            })
        });
    }
    group.finish();

    let mut group = c.benchmark_group("position_at_each_row");
    for count in [100, 1_000] {
        let (record, end) = long_record(count);
        let rows: Vec<NodePath> = record
            .line_through(&end)
            .expect("末端に着く")
            .map(|row| row.node().path())
            .collect();
        group.bench_with_input(BenchmarkId::from_parameter(count), &rows, |b, rows| {
            b.iter(|| {
                for path in rows {
                    black_box(record.position_at(black_box(path)).expect("着く"));
                }
            })
        });
    }
    group.finish();

    let mut group = c.benchmark_group("display_text_of_line");
    for count in [100, 1_000, 10_000] {
        let (record, end) = long_record(count);
        group.bench_with_input(BenchmarkId::from_parameter(count), &end, |b, end| {
            b.iter(|| {
                record
                    .line_through(black_box(end))
                    .expect("末端に着く")
                    .for_each(|row| {
                        black_box(row.display_text());
                    })
            })
        });
    }
    group.finish();

    let mut group = c.benchmark_group("display_text_of_each_node");
    for count in [100, 1_000] {
        let (record, end) = long_record(count);
        group.bench_with_input(BenchmarkId::from_parameter(count), &end, |b, end| {
            b.iter(|| {
                record
                    .line_through(black_box(end))
                    .expect("末端に着く")
                    .for_each(|row| {
                        black_box(row.node().display_text());
                    })
            })
        });
    }
    group.finish();
}

criterion_group!(benches, line);
criterion_main!(benches);
