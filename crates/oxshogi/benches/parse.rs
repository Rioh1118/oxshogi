//! 棋譜を読み書きする時間を測る。
//!
//! KI2 を書くときは、同じ種類の駒が動ける場合の相対表記（R-NOT-004）を求めるため、KIF を書くより時間がかかる。
//!
//! `rustc -vV` のホストと `uname -m` のアーキテクチャが異なる場合は、`--target` を指定する。
//! 指定しないとエミュレーションで実行され、時間がおよそ2倍になる。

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

/// リポジトリの棋譜と、手元にあれば大きい棋譜を返す。
///
/// 書く時間の差が大きいのは `bug_mega.kif`（約 16,000 手、分岐 1,347）だが、リポジトリには入っていない。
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

fn bench_read_other_formats(c: &mut Criterion) {
    for (name, path) in cases() {
        let record = import_kif(&load(&path)).expect("parse failed").record;
        let mut cursor = RecordCursor::new(&record);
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

/// 文字コードと形式を判定して読む。obs-shogi がファイルを開く処理に相当する。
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
