//! 期待値のファイル（`data/expected/`）を読み、書き直す。
//!
//! 環境変数 `OXSHOGI_UPDATE_EXPECTED=1` を付けてテストを流すと、期待値と比べるテストは、比べる代わりに oxshogi の
//! 結果で期待値のファイルを書き直して通る。書き直したファイルの差分が、振る舞いの変わった所になる。
//! 使い方は `CONTRIBUTING.md` の「期待値を書き直す」。

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

const UPDATE_VARIABLE: &str = "OXSHOGI_UPDATE_EXPECTED";

/// 期待値を書き直すために流しているか。
pub(crate) fn is_updating() -> bool {
    std::env::var(UPDATE_VARIABLE).is_ok_and(|value| value == "1")
}

/// `data/expected/` からの相対パス `relative` のファイルの場所。
pub(crate) fn path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("data/expected")
        .join(relative)
}

pub(crate) fn read(relative: &str) -> Value {
    serde_json::from_slice(&fs::read(path(relative)).unwrap()).unwrap()
}

/// 字下げして開く深さ。ルートを 0 と数え、これより深い配列とオブジェクトは1行に書く。
/// 1つの手・1つの呼び出し・1つの観測が1行になる深さにすると、書き直した差分を行で読める。
#[derive(Clone, Copy)]
pub(crate) struct Layout {
    pub(crate) arrays: usize,
    pub(crate) objects: usize,
}

/// `relative` のファイルを `value` で書き直す。オブジェクトのキーは名前の順に並ぶ。
/// 書きかけのファイルを同じ時に流れる別のテストが読まないよう、隣に書いてから置き換える。
pub(crate) fn write(relative: &str, value: &Value, layout: Layout) {
    let path = path(relative);
    let written = path.with_extension("json.new");
    fs::write(&written, text(value, layout)).unwrap();
    fs::rename(&written, &path).unwrap();
}

/// `value` を、`layout` の深さまで字下げした JSON の文字列にする。末尾に改行を付ける。
pub(crate) fn text(value: &Value, layout: Layout) -> String {
    let mut out = String::new();
    format(value, 0, layout, &mut out);
    out.push('\n');
    out
}

fn format(value: &Value, depth: usize, layout: Layout, out: &mut String) {
    let indent = "  ".repeat(depth + 1);
    let close = "  ".repeat(depth);
    match value {
        Value::Array(items) if depth <= layout.arrays && !items.is_empty() => {
            out.push_str("[\n");
            for (at, item) in items.iter().enumerate() {
                if at > 0 {
                    out.push_str(",\n");
                }
                out.push_str(&indent);
                format(item, depth + 1, layout, out);
            }
            out.push('\n');
            out.push_str(&close);
            out.push(']');
        }
        Value::Object(fields) if depth <= layout.objects && !fields.is_empty() => {
            out.push_str("{\n");
            for (at, (key, field)) in fields.iter().enumerate() {
                if at > 0 {
                    out.push_str(",\n");
                }
                out.push_str(&indent);
                out.push_str(&serde_json::to_string(key).unwrap());
                out.push_str(": ");
                format(field, depth + 1, layout, out);
            }
            out.push('\n');
            out.push_str(&close);
            out.push('}');
        }
        _ => out.push_str(&serde_json::to_string(value).unwrap()),
    }
}
