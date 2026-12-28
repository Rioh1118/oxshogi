//! 手を加えて終局を判定する時間を測る。
//!
//! カーソルを使い続ける場合は手数に依存せず、開始局面から作り直す場合は手数に比例する。
//! 実行: `cargo bench -p oxshogi --bench repetition`

use criterion::{criterion_group, criterion_main, BatchSize, BenchmarkId, Criterion, Throughput};
use oxshogi::{DoMoveOption, GameRules, Move, Position, Record, RecordCursor};
use std::collections::HashSet;
use std::hint::black_box;
use std::num::NonZeroUsize;

const CHECKED: DoMoveOption = DoMoveOption {
    ignore_validation: false,
};

/// 玉、飛、金だけの局面。駒を取らずに、異なる局面を長く続けられる。
const START: &str = "r3k3g/9/9/9/9/9/9/9/G3K3R b - 1";

const RULES: GameRules = GameRules {
    try_rule: true,
    max_moves: NonZeroUsize::new(1_000_000),
};

/// 駒を取らず、王手でもなく、まだ現れていない局面になる合法手を選ぶ。なければ、駒を取らず王手でもない最初の手を選ぶ。
fn next_move(position: &Position, seen: &HashSet<String>, ply: usize) -> Move {
    let mut moves: Vec<Move> = position
        .list_legal_moves()
        .into_iter()
        .filter(|&played| {
            let mut after = position.clone();
            after.do_move(played, CHECKED);
            played.captured_piece_type().is_none() && !after.is_checked()
        })
        .collect();
    moves.sort_by_cached_key(|played| played.usi());
    assert!(!moves.is_empty(), "取らず王手もしない合法手がある");
    let offset = ply.wrapping_mul(7_919) % moves.len();
    let rotated = moves.iter().cycle().skip(offset).take(moves.len());
    rotated
        .copied()
        .find(|&played| {
            let mut after = position.clone();
            after.do_move(played, CHECKED);
            !seen.contains(&after.sfen())
        })
        .unwrap_or(moves[0])
}

fn line(count: usize) -> Vec<Move> {
    let mut position = Position::from_sfen(START).expect("読める SFEN");
    let mut seen = HashSet::from([position.sfen()]);
    (0..count)
        .map(|ply| {
            let played = next_move(&position, &seen, ply);
            position.do_move(played, CHECKED);
            seen.insert(position.sfen());
            played
        })
        .collect()
}

fn record_of(moves: &[Move]) -> (Record, RecordCursor) {
    let mut record = Record::new(Position::from_sfen(START).expect("読める SFEN"));
    let mut cursor = RecordCursor::new(&record);
    for &played in moves {
        record
            .append(&mut cursor, played, CHECKED)
            .expect("合法手を足せる");
    }
    (record, cursor)
}

/// 1回の測定で加える手の数。
///
/// 1手ごとに複製すると、毎回 `HashMap` の拡張が起き、対局中の使い方と異なる結果になる。
const APPENDED: usize = 64;

fn append_and_judge(c: &mut Criterion) {
    let mut group = c.benchmark_group("append_and_judge");
    group.throughput(Throughput::Elements(APPENDED as u64));
    for count in [100, 1_000, 10_000] {
        let moves = line(count + APPENDED);
        let (base, continuation) = moves.split_at(count);
        let (record, cursor) = record_of(base);
        group.bench_with_input(
            BenchmarkId::from_parameter(count),
            continuation,
            |b, continuation| {
                b.iter_batched(
                    || (record.clone(), cursor.clone()),
                    |(mut record, mut cursor)| {
                        for &played in continuation {
                            record
                                .append(&mut cursor, black_box(played), CHECKED)
                                .expect("合法手を足せる");
                            black_box(cursor.judge_game_outcome(&RULES));
                        }
                        (record, cursor)
                    },
                    BatchSize::LargeInput,
                )
            },
        );
    }
    group.finish();

    let mut group = c.benchmark_group("rebuild_and_judge");
    for count in [100, 1_000] {
        let (record, _) = record_of(&line(count));
        group.bench_with_input(BenchmarkId::from_parameter(count), &record, |b, record| {
            b.iter(|| {
                let mut cursor = RecordCursor::new(record);
                cursor.goto(record, count);
                black_box(cursor.judge_game_outcome(&RULES))
            })
        });
    }
    group.finish();
}

criterion_group!(benches, append_and_judge);
criterion_main!(benches);
