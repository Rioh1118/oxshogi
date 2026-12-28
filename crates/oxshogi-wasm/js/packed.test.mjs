// `src/packed.rs` と `src/packed.js` のテスト。
//
// calls.test.mjs の期待値は JSON なので、`null` とキーがない場合の違いと、キーの順を比べられない。ここではそれらを検査する。

import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import * as ox from "./load.mjs";

// wasm-bindgen は `packed.js` を `snippets/` の下に複製する。URL が同じなので、WASM が使っているモジュールを読み込める。
const snippets = new URL("../pkg/snippets/", import.meta.url);
const snippet = readdirSync(snippets).find((dir) =>
  readdirSync(new URL(`${dir}/src/`, snippets)).includes("packed.js"),
);
const { shapeUsage } = await import(new URL(`${snippet}/src/packed.js`, snippets));

const kif = readFileSync(
  new URL("../../oxshogi/data/tests/kif/Shogidokoro.kifu", import.meta.url),
  "utf8",
);

// 値に含まれる全部のオブジェクトについて、キーの並びを集める。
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
  // 使われないリテラルがあれば、Rust の型のフィールドの名前か順が変わっている。
  assert.deepEqual(unusedLiterals, []);
  // リテラルを使わないのは、`{ type: "resign" }` のような特殊な指し手だけ。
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
  // serde_json はキーを辞書順に並べる。JavaScript は、整数のキーを先に小さい順に並べる。
  record = record.setCustomData(record.first, { b: 1, 10: 2, 2: 3, a: 4 });
  assert.deepEqual(Object.keys(record.nodes()[0].customData), ["2", "10", "a", "b"]);
  const [plain] = new ox.Record().nodes();
  assert.equal("customData" in plain, false);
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
