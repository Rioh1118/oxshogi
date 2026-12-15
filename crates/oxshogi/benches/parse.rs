//! 読み書きのベンチマーク。
//!
//! 書く側も測る。利用者は保存のときにこの crate で書き（R-REQ-002）、その費用は読む側に比例しない。
//! KI2 を書くには、指し手ごとに複数の駒が動けるときの区別（R-NOT-004）を盤の上で求めるが、
//! KIF を読むのは文字列の解析だけ。
//!
//! **ネイティブで測る。** `rustc` の host triple が CPU と合わない機械では、`cargo bench` が
//! host 向けにビルドしてエミュレーションで走り、数字がおよそ2倍になって順位も入れ替わりうる。
//! `rustc -vV` と `uname -m` が食い違うなら、`--target` を付ける。

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use criterion::{criterion_group, criterion_main, BatchSize, Criterion};
use oxshogi::{
    export_csa, export_ki2, export_kif, import_ki2, import_kif, import_record_bytes, import_usen,
    import_usi, CsaExportOptions, Ki2ExportOptions, KifExportOptions, Record, RecordCursor,
};
use std::fs;
use std::path::Path;

fn load(path: &str) -> String {
    let bytes = fs::read(path).unwrap_or_else(|e| panic!("failed to read {path}: {e}"));
    let (cow, _, had_errors) = encoding_rs::SHIFT_JIS.decode(&bytes);
    if had_errors {
        let (cow_utf8, _, _) = encoding_rs::UTF_8.decode(&bytes);
        cow_utf8.into_owned()
    } else {
        cow.into_owned()
    }
}

/// git に載っている棋譜と、手元にあれば大きな2つの棋譜。
///
/// 書く側の費用が見えるのは `bug_mega.kif`（16k 手、分岐 1347）だが、git に載らない `test/` に
/// あるので、無くても走る。
fn cases() -> Vec<(String, String)> {
    let mut out = vec![(
        "Shogidokoro".to_owned(),
        "data/tests/kif/Shogidokoro.kif".to_owned(),
    )];
    for name in ["bug_mega", "bug_big"] {
        let path = format!("test/{name}.kif");
        if Path::new(&path).exists() {
            out.push((name.to_owned(), path));
        }
    }
    out
}

fn bench_parse(c: &mut Criterion) {
    for (name, path) in cases() {
        let src = load(&path);
        let mut group = c.benchmark_group("parse_kif");
        if name == "bug_mega" {
            group.sample_size(10);
        }
        group.bench_function(&name, |b| {
            b.iter_batched(
                || src.clone(),
                |s| import_kif(&s).expect("parse failed"),
                BatchSize::SmallInput,
            );
        });
        group.finish();
    }
}

struct Writer {
    group_name: &'static str,
    run: fn(&Record) -> String,
}

fn bench_write(c: &mut Criterion) {
    for (name, path) in cases() {
        let record = import_kif(&load(&path)).expect("parse failed").record;
        let writers = [
            Writer {
                group_name: "to_ki2",
                run: |r| export_ki2(r, &Ki2ExportOptions::default()),
            },
            Writer {
                group_name: "to_kif",
                run: |r| export_kif(r, &KifExportOptions::default()),
            },
            Writer {
                group_name: "to_csa",
                run: |r| export_csa(r, &CsaExportOptions::default()),
            },
        ];
        for Writer { group_name, run } in writers {
            let mut group = c.benchmark_group(group_name);
            if name == "bug_mega" {
                group.sample_size(10);
            }
            group.bench_function(&name, |b| b.iter(|| run(&record)));
            group.finish();
        }
    }
}

/// KIF のほかの、読む途中でカーソルを動かす形式。同じ棋譜を書いてから読む。
fn bench_read_other_formats(c: &mut Criterion) {
    for (name, path) in cases() {
        let record = import_kif(&load(&path)).expect("parse failed").record;
        let mut cursor = RecordCursor::new(&record);
        // 本譜の末端まで動かし、USI に全部の手を書く。
        cursor.goto(&record, usize::MAX);
        let ki2 = export_ki2(&record, &Ki2ExportOptions::default());
        let usen = cursor.usen(&record).expect("usen").0;
        let usi = cursor.usi(&record).expect("usi");
        let mut group = c.benchmark_group("read_other_formats");
        group.bench_function(format!("{name}/ki2"), |b| b.iter(|| import_ki2(&ki2)));
        group.bench_function(format!("{name}/usen"), |b| {
            b.iter(|| import_usen(&usen, 0, 0))
        });
        group.bench_function(format!("{name}/usi"), |b| b.iter(|| import_usi(&usi)));
        group.finish();
    }
}

/// ファイルのバイト列から、文字コードと形式を判定して読む。obs-shogi がファイルを開く道。
fn bench_open_bytes(c: &mut Criterion) {
    for (name, path) in cases() {
        let bytes = fs::read(&path).unwrap_or_else(|e| panic!("failed to read {path}: {e}"));
        let mut group = c.benchmark_group("open_bytes");
        if name == "bug_mega" {
            group.sample_size(10);
        }
        group.bench_function(&name, |b| b.iter(|| import_record_bytes(&bytes)));
        group.finish();
    }
}

criterion_group!(
    benches,
    bench_parse,
    bench_write,
    bench_read_other_formats,
    bench_open_bytes
);
criterion_main!(benches);
