//! 千日手と終局の判定を持ち回る費用のベンチマーク。Issue #15 の完了の条件の1つ。
//!
//! 手数を 10 倍ずつ変えた棋譜の末端で、手を1つ足して（`Record::append`）終局を判定する（`RecordCursor::judge_game_outcome`）
//! 費用が、手数で伸びないことを見る。64 手を続けて足して測り、1手あたりの時間は `thrpt` の逆数で見る。比べる相手として、カーソルを開始局面から作り直して末端まで進めてから判定する形も
//! 測る。こちらは手数に比例する。時間は機械で揺れるので、閾値で落とさない。数字は
//! `cargo bench -p oxshogi --bench repetition` で見る。

use criterion::{criterion_group, criterion_main, BatchSize, BenchmarkId, Criterion, Throughput};
use oxshogi::{DoMoveOption, GameRules, Move, Position, Record, RecordCursor};
use std::collections::HashSet;
use std::hint::black_box;
use std::num::NonZeroUsize;

const CHECKED: DoMoveOption = DoMoveOption {
    ignore_validation: false,
};

// 玉と飛と金だけの局面。取る手と王手を指さないので駒が減らず、詰まずに、同じ局面を避けて長く指し続けられる。
const START: &str = "r3k3g/9/9/9/9/9/9/9/G3K3R b - 1";

const RULES: GameRules = GameRules {
    try_rule: true,
    max_moves: NonZeroUsize::new(1_000_000),
};

// 取らず王手もしない合法手のうち、まだ現れていない局面へ進む手を選ぶ。無ければその最初。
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

// 開始局面から指す `count` 手。局面はおおむね全部違う。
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

// 手 `moves` を足した、分岐の無い棋譜と、その末端にいるカーソル。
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

// 続けて足す手の数。1手ずつ複製から測ると、複製した表は余りの枠を持たず、足すたびに表の全体を写し直す。対局では
// 表を持ち回るので、写し直しは表が倍になるときだけで、1手あたりでは手数によらない。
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
