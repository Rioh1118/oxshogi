//! 1つの手順の全部の局面と、指し手の表記を得る時間を測る。
//!
//! `Record::line_through` の時間は手数に比例し、1手ごとに `Record::position_at` か `Node::display_text` を呼ぶと、
//! 手数の2乗に比例する。実行: `cargo bench -p oxshogi --bench line`

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
use oxshogi::{DoMoveOption, NodePath, Position, Record};
use std::hint::black_box;

const UNCHECKED: DoMoveOption = DoMoveOption {
    ignore_validation: true,
};

/// 玉の往復を `count` 手続けた棋譜と、最後の手の位置を作る。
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
