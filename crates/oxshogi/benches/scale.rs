//! 手数と変化の数を増やしたときの費用のベンチマーク。
//!
//! 全部のノードに付く値（合計の消費時間と、消費時間の表示の文字列）を引く費用、KIF・JKF を書く費用、変化の多い棋譜を
//! 読む費用が、手数とノードの数に比例することを、手数を 10 倍ずつ変えて見る。合法手の一覧の1回の費用も測る。
//! 見出しのキーの数、1つのノードのコメントの行の数、しおりの種類の数、USI の行の数も、10 倍ずつ変えて見る。
//! 時間は機械で揺れるので、閾値で落とさない。数字は `cargo bench -p oxshogi --bench scale` で見る。

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
use oxshogi::{
    export_jkf_string, export_kif, import_jkf_string, import_kif, import_usi, DoMoveOption,
    ElapsedTotals, KifExportOptions, NodeId, Position, Record,
};
use std::hint::black_box;

const UNCHECKED: DoMoveOption = DoMoveOption {
    ignore_validation: true,
};

// 玉を行き来させる手を `count` 手続け、どの手にも 3 秒の消費時間を付けた、分岐の無い棋譜と、本譜のノード。
fn long_record(count: usize) -> (Record, Vec<NodeId>) {
    let mut record = Record::default();
    let mut position = Position::new();
    let mut line = vec![record.first().id()];
    for usi in ["5i4h", "5a4b", "4h5i", "4b5a"].iter().cycle().take(count) {
        let played = position.create_move_by_usi(usi).expect("玉の移動を作れる");
        position.do_move(played, UNCHECKED);
        let last = *line.last().expect("開始局面のノードがある");
        let appended = record
            .append_after(last, played, UNCHECKED)
            .expect("玉の移動を足せる");
        record
            .node_mut(appended)
            .expect("足したノード")
            .set_elapsed_ms(3000.0);
        line.push(appended);
    }
    (record, line)
}

// `long_record` の本譜の各手数に、端の歩を突く1手の変化を付けた棋譜。変化の1手目は、本譜の長さに比例する深さにある。
fn record_with_a_variation_at_every_ply(count: usize) -> Record {
    let (mut record, line) = long_record(count);
    for (ply, &parent) in line.iter().enumerate().take(count) {
        let usi = if ply % 2 == 0 { "1g1f" } else { "1c1d" };
        let position = record.node(parent).expect("本譜のノード").position();
        let played = position.create_move_by_usi(usi).expect("端の歩を突ける");
        record
            .append_after(parent, played, UNCHECKED)
            .expect("変化を足せる");
    }
    record
}

fn scale(c: &mut Criterion) {
    let mut group = c.benchmark_group("elapsed_totals_of_every_node");
    for count in [100, 1_000, 10_000] {
        let (record, _) = long_record(count);
        group.bench_with_input(BenchmarkId::from_parameter(count), &record, |b, record| {
            b.iter(|| {
                let mut totals = ElapsedTotals::new(record);
                for node in record.iter() {
                    black_box(totals.time_text(node));
                }
            })
        });
    }
    group.finish();

    let mut group = c.benchmark_group("export_kif_with_times");
    for count in [100, 1_000, 10_000] {
        let (record, _) = long_record(count);
        let options = KifExportOptions::default();
        group.bench_with_input(BenchmarkId::from_parameter(count), &record, |b, record| {
            b.iter(|| black_box(export_kif(record, &options)))
        });
    }
    group.finish();

    let mut group = c.benchmark_group("export_jkf_with_times");
    for count in [100, 1_000, 10_000] {
        let (record, _) = long_record(count);
        group.bench_with_input(BenchmarkId::from_parameter(count), &record, |b, record| {
            b.iter(|| black_box(export_jkf_string(record)))
        });
    }
    group.finish();

    let mut group = c.benchmark_group("import_kif_with_a_variation_at_every_ply");
    for count in [100, 1_000, 10_000] {
        let text = export_kif(
            &record_with_a_variation_at_every_ply(count),
            &KifExportOptions::default(),
        );
        group.bench_with_input(BenchmarkId::from_parameter(count), &text, |b, text| {
            b.iter(|| black_box(import_kif(text).expect("書いた KIF を読める")))
        });
    }
    group.finish();

    let mut group = c.benchmark_group("import_jkf_with_a_variation_at_every_ply");
    for count in [100, 1_000, 10_000] {
        let text = export_jkf_string(&record_with_a_variation_at_every_ply(count));
        group.bench_with_input(BenchmarkId::from_parameter(count), &text, |b, text| {
            b.iter(|| black_box(import_jkf_string(text).expect("書いた JKF を読める")))
        });
    }
    group.finish();

    let mut group = c.benchmark_group("list_legal_moves");
    let positions = [
        (
            "standard",
            "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1",
        ),
        (
            "many_in_hand",
            "8l/1l+R2P3/p2pBG1pp/kps1p4/Nn1P2G2/P1P1P2PP/1PS6/1KSG3+r1/LN2+p3L b Sbgn3p 124",
        ),
    ];
    for (name, sfen) in positions {
        let position = Position::from_sfen(sfen).expect("SFEN を読める");
        group.bench_with_input(
            BenchmarkId::from_parameter(name),
            &position,
            |b, position| b.iter(|| black_box(position.list_legal_moves())),
        );
    }
    group.finish();
}

// KIF の指し手の表の見出し。
const KIF_MOVES_HEADER: &str = "手数----指手---------消費時間--\n";

fn lines(c: &mut Criterion) {
    let mut group = c.benchmark_group("import_kif_with_many_header_keys");
    for count in [100, 1_000, 10_000] {
        let mut text = String::new();
        for key in 0..count {
            text.push_str(&format!("key{key}：value\n"));
        }
        text.push_str(KIF_MOVES_HEADER);
        text.push_str("   1 ７六歩(77)\n");
        group.bench_with_input(BenchmarkId::from_parameter(count), &text, |b, text| {
            b.iter(|| black_box(import_kif(text).expect("見出しの多い KIF を読める")))
        });
    }
    group.finish();

    let mut group = c.benchmark_group("import_jkf_with_many_header_keys");
    for count in [100, 1_000, 10_000] {
        let keys: Vec<String> = (0..count)
            .map(|key| format!("\"key{key}\":\"value\""))
            .collect();
        let text = format!("{{\"header\":{{{}}},\"moves\":[{{}}]}}", keys.join(","));
        group.bench_with_input(BenchmarkId::from_parameter(count), &text, |b, text| {
            b.iter(|| black_box(import_jkf_string(text).expect("見出しの多い JKF を読める")))
        });
    }
    group.finish();

    let mut group = c.benchmark_group("import_kif_with_a_long_comment_on_one_move");
    for count in [100, 1_000, 10_000] {
        let mut text = String::from(KIF_MOVES_HEADER);
        text.push_str("   1 ７六歩(77)\n");
        for _ in 0..count {
            text.push_str("*0123456789012345678901234567890123456789\n");
        }
        group.bench_with_input(BenchmarkId::from_parameter(count), &text, |b, text| {
            b.iter(|| black_box(import_kif(text).expect("コメントの長い KIF を読める")))
        });
    }
    group.finish();

    let mut group = c.benchmark_group("bookmarks_all_different");
    for count in [1_000, 10_000, 100_000] {
        let (mut record, line) = long_record(count);
        for (ply, &id) in line.iter().enumerate().skip(1) {
            record
                .node_mut(id)
                .expect("本譜のノード")
                .set_bookmark(format!("b{ply}"));
        }
        group.bench_with_input(BenchmarkId::from_parameter(count), &record, |b, record| {
            b.iter(|| black_box(record.bookmarks()))
        });
    }
    group.finish();

    let mut group = c.benchmark_group("import_usi_with_a_move_on_every_line");
    for count in [1_000, 10_000, 100_000] {
        let mut text = String::from("position startpos moves");
        for usi in ["5i4h", "5a4b", "4h5i", "4b5a"].iter().cycle().take(count) {
            text.push(' ');
            text.push_str(usi);
            text.push('\n');
        }
        group.bench_with_input(BenchmarkId::from_parameter(count), &text, |b, text| {
            b.iter(|| black_box(import_usi(text).expect("1行に1手の USI を読める")))
        });
    }
    group.finish();
}

criterion_group!(benches, scale, lines);
criterion_main!(benches);
