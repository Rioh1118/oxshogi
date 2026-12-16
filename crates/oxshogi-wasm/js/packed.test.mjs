// 返す値を詰めたバイト列から組む所（`src/packed.rs`・`src/packed.js`）。
//
// 値が今までの組み方（serde-wasm-bindgen）と同じことは、`calls.test.mjs` の期待値が見る。ここでは、期待値の JSON で
// 見分けられない値（`null` と欠けた欄、欄の順）と、並びを分けて詰める所、JS の側のリテラルの並びを見る。
import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import * as ox from "./load.mjs";

// wasm-bindgen が `snippets/<crate>-<hash>/src/` に写した `packed.js`。同じ URL なので、WASM が使うものと同じモジュール。
const snippets = new URL("../pkg/snippets/", import.meta.url);
const snippet = readdirSync(snippets).find((dir) =>
  readdirSync(new URL(`${dir}/src/`, snippets)).includes("packed.js"),
);
const { shapeUsage } = await import(new URL(`${snippet}/src/packed.js`, snippets));

const kif = readFileSync(
  new URL("../../oxshogi/data/tests/kif/Shogidokoro.kifu", import.meta.url),
  "utf8",
);

// 値の中のオブジェクトの欄の名前の並びを、全部集める。
function shapesIn(value, found = new Set()) {
  if (value === null || typeof value !== "object") return found;
  if (!Array.isArray(value)) found.add(Object.keys(value).join(","));
  for (const inner of Object.values(value)) shapesIn(inner, found);
  return found;
}

test("局面・手・ノード・行の形は、JS の側のリテラルの並びと合う", () => {
  const { record } = ox.importKIF(kif);
  const nodes = record.nodes();
  const withData = record.setCustomData(nodes[1].id, 1).nodes();
  const rows = record.lineThrough(record.nodePath(nodes.findLast((node) => node.isLastMove).id));
  const returned = [nodes, withData, rows];
  for (const row of rows.slice(0, 30)) {
    returned.push(ox.positionFromSFEN(row.sfen), ox.listLegalMoves(row.sfen));
  }
  assert.ok(withData.some((node) => "customData" in node));
  const { unusedLiterals, assigned } = shapeUsage();
  // 使われないリテラルは、Rust の型の欄の名前か順が変わって、並びが合わなくなったもの。
  assert.deepEqual(unusedLiterals, []);
  // リテラルを持たずに組んだ形は、特殊な指し手（`{ type: "resign" }` など）だけ。
  const slow = [...shapesIn(returned)].filter((keys) => assigned.includes(keys));
  assert.deepEqual(slow, ["type"]);
});

test("利用者のデータの null・欄の順・長い文字列・小数を、そのまま返す", () => {
  const long = "あ".repeat(100) + "😀";
  const values = [
    null,
    0,
    2 ** 53 - 1,
    -(2 ** 31) - 1,
    1.5,
    1e300,
    "",
    long,
    "a".repeat(63),
    "a".repeat(64),
    { b: 1, 10: 2, 2: 3, a: [0.25, null, { "": "空" }] },
    [[], {}, [null]],
  ];
  let record = new ox.Record();
  for (const value of values) {
    record = record.setCustomData(record.first, value);
    const [node] = record.nodes();
    assert.deepStrictEqual(node.customData, value);
  }
  // 利用者のデータのオブジェクトは、Rust の側（serde_json）で鍵の順に並ぶ。JS は整数の鍵を先に置く。
  record = record.setCustomData(record.first, { b: 1, 10: 2, 2: 3, a: 4 });
  assert.deepEqual(Object.keys(record.nodes()[0].customData), ["2", "10", "a", "b"]);
  const [plain] = new ox.Record().nodes();
  assert.equal("customData" in plain, false);
  // ノードの値の無い欄は null（`missing_as_null`）。手の値の無い欄も、手を返す関数では null。
  assert.equal(plain.prev, null);
  const played = ox.createMoveByUSI(
    "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1",
    "7g7f",
  );
  assert.equal(played.capturedPieceType, null);
});

test("256 個を超える並びも、1つずつ引いた値と同じ順と値で返す", () => {
  const moves = Array.from({ length: 150 }, () => "5i5h 5a5b 5h5i 5b5a").join(" ");
  const { record } = ox.importUSI(`position startpos moves ${moves}`);
  const nodes = record.nodes();
  assert.equal(nodes.length, 601);
  for (const node of nodes) assert.deepStrictEqual(node, record.node(node.id));
  const rows = record.lineThrough(record.nodePath(nodes.at(-1).id));
  assert.equal(rows.length, 601);
  assert.deepStrictEqual(
    rows.map((row) => row.node),
    nodes,
  );
  const cursor = new ox.RecordCursor(record);
  cursor.gotoNode(record, nodes.at(-1).id);
  assert.deepStrictEqual(cursor.movesBefore(record), nodes);
});
