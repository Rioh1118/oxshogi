//! README の性能の表にある、ネイティブの値を測る。
//!
//! `crates/oxshogi-wasm/bench/operations.mjs` と比べられるように、操作、入力、測り方を揃える。
//! criterion は JavaScript 側と測り方が異なるため使わない。
//!
//! Rust のホストと CPU のアーキテクチャが異なる場合は、`--target` を指定する（`parse.rs` を参照）。

use oxshogi::{
    export_ki2, export_kif, import_kif, import_usi, Ki2ExportOptions, KifExportOptions,
    RecordCursor,
};
use std::hint::black_box;
use std::time::{Duration, Instant};

const SAMPLES: usize = 15;
const SAMPLE: Duration = Duration::from_millis(200);
const LONG_PLIES: usize = 10_000;

/// 玉の往復を `plies` 手続けた USI を作る。
fn king_shuffle_usi(plies: usize) -> String {
    let moves: Vec<&str> = ["5i4h", "5a4b", "4h5i", "4b5a"]
        .iter()
        .copied()
        .cycle()
        .take(plies)
        .collect();
    format!("position startpos moves {}", moves.join(" "))
}

/// `SAMPLE` を超えるまで繰り返し、1回あたりの時間を返す。
fn sample<T>(run: &mut impl FnMut() -> T) -> Duration {
    let start = Instant::now();
    let mut iterations: u32 = 0;
    while start.elapsed() < SAMPLE {
        black_box(run());
        iterations += 1;
    }
    start.elapsed() / iterations
}

fn measure<T>(name: &str, mut run: impl FnMut() -> T) {
    // 最初の測定は、キャッシュなどの影響を受けるため使わない。
    sample(&mut run);
    let mut times: Vec<Duration> = (0..SAMPLES).map(|_| sample(&mut run)).collect();
    times.sort();
    let micros = times[SAMPLES / 2].as_secs_f64() * 1e6;
    if micros >= 100.0 {
        println!("| {name} | {micros:.0} µs |");
    } else {
        println!("| {name} | {micros:.1} µs |");
    }
}

fn main() {
    let (game, _, _) =
        encoding_rs::SHIFT_JIS.decode(include_bytes!("../data/tests/kif/commented_game.kif"));
    let game = game.into_owned();
    let record = import_kif(&game).expect("自作の棋譜を読める").record;
    let mut cursor = RecordCursor::new(&record);
    cursor.goto(&record, usize::MAX);
    let game_usi = cursor.usi(&record).expect("本譜の末端の USI");
    let game_plies = game_usi.split(' ').count() - 3;
    let long_record = import_usi(&king_shuffle_usi(LONG_PLIES))
        .expect("玉の行き来を読める")
        .record;
    let long_kif = export_kif(&long_record, &KifExportOptions::default());

    println!("| 操作 | oxshogi（ネイティブ） |");
    println!("| --- | --- |");
    measure(
        &format!("KIF を読む（{game_plies} 手、コメントつき）"),
        || import_kif(&game),
    );
    measure("KIF を書く（同じ棋譜）", || {
        export_kif(&record, &KifExportOptions::default())
    });
    measure("KI2 を書く（同じ棋譜）", || {
        export_ki2(&record, &Ki2ExportOptions::default())
    });
    measure("USI の position を読む（同じ手順）", || {
        import_usi(&game_usi)
    });
    measure("KIF を読む（10,000 手）", || import_kif(&long_kif));
}
