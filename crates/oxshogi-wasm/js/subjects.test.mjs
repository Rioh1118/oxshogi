// 題材の回帰のテスト（WASM）: data/tests/ の棋譜を WASM の API で読み書きし、題材の期待値（data/expected/subjects/）と比べる。
// 比べ方は Rust の tests/subjects.rs と同じ。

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
import { recordFromTree, recordOut, subjectExpectations, subjectText } from "./expected.mjs";

const subjects = subjectExpectations();
// 期待値のフォルダの読みが壊れて0件になったことを「違いが無い」と読ませないための下限。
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
  t.diagnostic(`題材 ${subjects.length} 件`);
  assert.ok(subjects.length >= MIN_SUBJECTS, String(subjects.length));
});

test("全部の題材を WASM の読み手で読んで書いた JKF が期待値と同じ", () => {
  for (const expected of subjects) {
    assert.deepEqual(exportJKF(readWithWasm(expected.input)), expected.jkf, expected.input);
  }
});

test("全部の題材を WASM の読み手で読んだ木が期待値と同じ", () => {
  for (const expected of subjects) {
    const read = recordOut(readWithWasm(expected.input)).tree;
    const fields = ["prev", "move", "comment", "bookmark", "elapsedMs", "customData"];
    const tree = {
      initialPosition: expected.initialPosition,
      metadata: expected.metadata,
      nodes: expected.nodes.map((node) =>
        Object.fromEntries(fields.filter((field) => field in node).map((field) => [field, node[field]])),
      ),
    };
    assert.deepEqual(read, tree, expected.input);
  }
});

test("全部の題材の期待値の木を WASM の版に組んで書いた JKF が期待値と同じ", () => {
  for (const expected of subjects) {
    const { record } = recordFromTree(expected);
    const written = exportJKF(record);
    assert.deepEqual(JSON.parse(exportJKFString(record)), written, expected.input);
    assert.deepEqual(written, expected.jkf, expected.input);
  }
});

test("期待値の JKF のオブジェクトを読んで書き直すと同じ JKF になる", () => {
  for (const expected of subjects) {
    assert.deepEqual(exportJKF(importJKF(expected.jkf)), expected.jkf, expected.input);
  }
});
