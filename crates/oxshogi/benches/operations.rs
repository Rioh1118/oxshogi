//! README の性能の表の、ネイティブの列を測る。
//!
//! WASM と tsshogi の列（`crates/oxshogi-wasm/bench/operations.mjs`）と、同じ操作を同じ入力と同じ測り方で測る。
//! 測り方は、`SAMPLE` を超えるまで繰り返した1回あたりの時間を `SAMPLES` 個取り、その中央値。
//! criterion を使わないのは、JS の側と測り方を揃えるため。
//!
//! 入力は、自作の棋譜（docs/test-data-sources.md の「自作の題材」）と、ここで作る棋譜だけ。
//!
//! **ネイティブで測る。** `rustc -vV` の host と `uname -m` が食い違うなら `--target` を付ける（`parse.rs` の冒頭）。

use oxshogi::{
    export_ki2, export_kif, import_kif, import_usi, Ki2ExportOptions, KifExportOptions,
    RecordCursor,
};
use std::hint::black_box;
use std::time::{Duration, Instant};

const SAMPLES: usize = 15;
const SAMPLE: Duration = Duration::from_millis(200);
const LONG_PLIES: usize = 10_000;

// 玉を行き来させる手を `plies` 手続けた USI。JS の側と同じ手。
fn king_shuffle_usi(plies: usize) -> String {
    let moves: Vec<&str> = ["5i4h", "5a4b", "4h5i", "4b5a"]
        .iter()
        .copied()
        .cycle()
        .take(plies)
        .collect();
    format!("position startpos moves {}", moves.join(" "))
}

// 1つの標本: `SAMPLE` を超えるまで繰り返し、1回あたりの時間を返す。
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
    // 1標本を捨てて温める。JS の側と揃える。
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
