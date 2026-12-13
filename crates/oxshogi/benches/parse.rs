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
    export_csa, export_ki2, export_kif, import_kif, CsaExportOptions, Ki2ExportOptions,
    KifExportOptions, Record,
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

criterion_group!(benches, bench_parse, bench_write);
criterion_main!(benches);
