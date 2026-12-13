// 境目の差分テスト（題材）: data/tests/ の棋譜を WASM の API で読み書きし、tsshogi で読んだ正解（data/tsshogi/）と比べる。
// 比べ方は Rust の tests/tsshogi_diff.rs と同じ4つで、許す違いも同じ一覧（data/tsshogi-allowed-differences.json）を読む。

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  exportJKF,
  exportJKFString,
  importCSA,
  importJKF,
  importJKFString,
  importKI2,
  importKIF,
} from "./load.mjs";
import {
  allowedDifferences,
  jsonDifferences,
  recordFromTree,
  recordOut,
  subjectGoldens,
  subjectText,
  unexplained,
} from "./golden.mjs";

const goldens = subjectGoldens();
// 正解のフォルダの読みが壊れて0件になったことを「違いが無い」と読ませないための下限。
const MIN_SUBJECTS = 51;

function extension(input) {
  return input.slice(input.lastIndexOf(".") + 1);
}

// 形式の読み手で読む。Rust の read_with_new_reader と同じく、拡張子で読み手を選ぶ。
function readWithWasm(input) {
  const text = subjectText(input);
  switch (extension(input)) {
    case "kif":
    case "kifu":
      return importKIF(text).record;
    case "ki2":
    case "ki2u":
      return importKI2(text).record;
    case "csa":
      return importCSA(text).record;
    default:
      return importJKFString(text);
  }
}

test("題材の数が下限を下回らない", (t) => {
  t.diagnostic(`題材 ${goldens.length} 件`);
  assert.ok(goldens.length >= MIN_SUBJECTS, String(goldens.length));
  assert.ok(goldens.every((golden) => golden.tsshogi === "2.3.4" && golden.error === undefined));
});

test("全部の題材を WASM の読み手で読んで書いた JKF が tsshogi と同じ", () => {
  const allowed = allowedDifferences(true);
  const problems = goldens.flatMap((golden) =>
    unexplained(golden.input, jsonDifferences(golden.jkf, exportJKF(readWithWasm(golden.input))), allowed),
  );
  assert.deepEqual(problems, []);
});

test("全部の題材を WASM の読み手で読んだ木が tsshogi と同じ", () => {
  for (const golden of goldens) {
    const read = recordOut(readWithWasm(golden.input)).tree;
    // DIFF-011: CSA の $EVENT を、Rust は棋戦、tsshogi は表題に入れる。
    if (extension(golden.input) === "csa") {
      read.metadata.standard = read.metadata.standard.map(([key, value]) => [
        key === "tournament" ? "title" : key,
        value,
      ]);
    }
    const fields = ["prev", "move", "comment", "bookmark", "elapsedMs", "customData"];
    const expected = {
      initialPosition: golden.initialPosition,
      metadata: golden.metadata,
      nodes: golden.nodes.map((node) =>
        Object.fromEntries(fields.filter((field) => field in node).map((field) => [field, node[field]])),
      ),
    };
    assert.deepEqual(read, expected, golden.input);
  }
});

test("全部の題材の正解の木を WASM の版に組んで書いた JKF が tsshogi と同じ", () => {
  const allowed = allowedDifferences(false);
  const problems = goldens.flatMap((golden) => {
    const { record } = recordFromTree(golden);
    const written = exportJKF(record);
    assert.deepEqual(JSON.parse(exportJKFString(record)), written, golden.input);
    return unexplained(golden.input, jsonDifferences(golden.jkf, written), allowed);
  });
  assert.deepEqual(problems, []);
});

test("tsshogi が書いた JKF のオブジェクトを読んで書き直すと同じ JKF になる", () => {
  const allowed = allowedDifferences(false);
  const problems = goldens.flatMap((golden) =>
    unexplained(golden.input, jsonDifferences(golden.jkf, exportJKF(importJKF(golden.jkf))), allowed),
  );
  assert.deepEqual(problems, []);
});
