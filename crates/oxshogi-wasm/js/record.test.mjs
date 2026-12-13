// 版のオブジェクト（`Record`）とカーソル（`RecordCursor`）の、JS との境目の約束（#19、docs/decisions.md の 1）。
import assert from "node:assert/strict";
import { test } from "node:test";
import { Record, RecordCursor } from "./load.mjs";

const pawn76 = { from: { file: 7, rank: 7 }, to: { file: 7, rank: 6 }, promote: false, color: "black", pieceType: "pawn" };
const pawn34 = { from: { file: 3, rank: 3 }, to: { file: 3, rank: 4 }, promote: false, color: "white", pieceType: "pawn" };
const pawn26 = { from: { file: 2, rank: 7 }, to: { file: 2, rank: 6 }, promote: false, color: "black", pieceType: "pawn" };
const pawn84 = { from: { file: 8, rank: 3 }, to: { file: 8, rank: 4 }, promote: false, color: "white", pieceType: "pawn" };

// 編集の前後で、前の版の全部のノードと見出しが同じか。
function snapshot(record) {
  return JSON.stringify({ metadata: record.metadata, nodes: record.nodes(), initial: record.initialSfen });
}

test("編集の関数は新しい版のオブジェクトを返し、前の版の中身は変わらない", () => {
  const empty = new Record();
  const cursor = new RecordCursor(empty);
  const before = snapshot(empty);
  const first = empty.append(cursor, pawn76);
  assert.notEqual(first, empty);
  assert.equal(snapshot(empty), before);
  assert.equal(first.nodes().length, 2);

  const frozen = snapshot(first);
  const moved = first.append(cursor, pawn34);
  const commented = moved.setComment(cursor.current, "コメント");
  const bookmarked = commented.setBookmark(cursor.current, "しおり");
  const timed = bookmarked.setElapsedMs(cursor.current, 1500);
  const custom = timed.setCustomData(cursor.current, { score: 120 });
  const titled = custom.setMetadata({ standard: [["title", "題"]], custom: [["独自", "値"]] });
  const removed = titled.removeNextMove(titled.first);
  const cleared = removed.clear("9/9/9/9/9/9/9/9/9 b - 1");
  assert.equal(snapshot(first), frozen);
  assert.equal(moved.node(cursor.current).comment, "");
  assert.equal(commented.node(cursor.current).comment, "コメント");
  assert.equal(bookmarked.node(cursor.current).bookmark, "しおり");
  assert.equal(timed.node(cursor.current).elapsedMs, 1500);
  assert.deepEqual(custom.node(cursor.current).customData, { score: 120 });
  assert.deepEqual(titled.metadata, { standard: [["title", "題"]], custom: [["独自", "値"]] });
  assert.equal(removed.nodes().length, 1);
  assert.equal(cleared.initialSfen, "9/9/9/9/9/9/9/9/9 b - 1");
  assert.equal(titled.nodes().length, 3);
});

test("同じ版のオブジェクトは同一性で比べられ、別に作った版は同じ中身でも別のもの", () => {
  const record = new Record();
  const held = record;
  assert.equal(held, record);
  assert.notEqual(new Record(), record);
  const appended = record.appendAfter(record.first, pawn76);
  assert.equal(appended.record, appended.record);
  assert.notEqual(appended.record, record);
});

test("分岐の並べ替えと今の手の消去は、カーソルを tsshogi と同じ所へ動かし、前の版を変えない", () => {
  let record = new Record();
  const cursor = new RecordCursor(record);
  record = record.append(cursor, pawn76);
  cursor.goBack(record);
  record = record.append(cursor, pawn26);
  const second = cursor.current;
  assert.equal(record.node(second).branchIndex, 1);

  const beforeSwap = snapshot(record);
  const swapped = record.swapWithPreviousBranch(second, cursor);
  assert.equal(snapshot(record), beforeSwap);
  assert.equal(swapped.node(second).branchIndex, 0);
  assert.equal(cursor.current, second);

  const removed = swapped.removeCurrentMove(cursor);
  assert.equal(cursor.current, removed.first);
  assert.equal(removed.nodes().length, 2);
  assert.equal(swapped.nodes().length, 3);
});

test("カーソルは動かす関数で書き換わり、clone した別のカーソルは変わらない", () => {
  let record = new Record();
  const cursor = new RecordCursor(record);
  record = record.append(cursor, pawn76).append(cursor, pawn34);
  const kept = cursor.clone();
  assert.equal(cursor.goto(record, 0), true);
  assert.equal(cursor.current, record.first);
  assert.equal(kept.current, record.node(record.node(record.first).next).next);
  assert.equal(cursor.goForward(record), true);
  assert.equal(cursor.length(record), 2);
  assert.equal(cursor.moves(record).length, 3);
  assert.equal(cursor.movesBefore(record).length, 2);
});

test("足せない手は例外で返り、版もカーソルも変えず、同じインスタンスで次の呼び出しが通る", () => {
  const record = new Record();
  const cursor = new RecordCursor(record);
  const before = snapshot(record);
  assert.throws(() => record.append(cursor, pawn34), Error);
  assert.equal(cursor.current, record.first);
  assert.equal(snapshot(record), before);
  assert.equal(record.append(cursor, pawn76).nodes().length, 2);
});

test("壊れた入力は例外で返り、同じインスタンスで次の呼び出しが通る", () => {
  const record = new Record();
  assert.throws(() => new Record("壊れた SFEN"), Error);
  assert.throws(() => record.node("壊れた NodeId"), Error);
  assert.throws(() => record.node(42), Error);
  assert.throws(() => record.setComment("1.999999", "無いノード"), Error);
  assert.throws(() => record.append(new RecordCursor(record), { from: "盤の外" }), Error);
  assert.throws(() => record.setMetadata({ standard: [["知らないキー", ""]], custom: [] }), Error);
  assert.throws(() => record.setCustomData(record.first, () => 1), Error);
  assert.throws(() => record.setCustomData(record.first, 1n), Error);
  assert.equal(record.appendAfter(record.first, pawn84), undefined);
  assert.equal(record.append(new RecordCursor(record), pawn76).nodes().length, 2);
});

test("別の版のノードを渡すと、無いノードとして扱う", () => {
  const base = new Record();
  const one = base.appendAfter(base.first, pawn76);
  const other = new Record();
  assert.equal(other.node(one.node), undefined);
  assert.throws(() => other.setComment(one.node, "x"), Error);
  const cursor = new RecordCursor(other);
  assert.equal(cursor.gotoNode(other, one.node), false);
});

test("利用者のデータは JSON で表せる値だけを受け、黙って別の値に変えない", () => {
  const record = new Record();
  const cyclic = {};
  cyclic.self = cyclic;
  for (const value of [new Date(0), new Map([["a", 1]]), NaN, Infinity, [undefined], { a: undefined }, Symbol("s"), cyclic]) {
    assert.throws(() => record.setCustomData(record.first, value), Error, String(value));
  }
  const plain = Object.assign(Object.create(null), { list: [1, "a", true, null, { nested: 2 }] });
  assert.deepEqual(record.setCustomData(record.first, plain).node(record.first).customData, {
    list: [1, "a", true, null, { nested: 2 }],
  });
  assert.equal(record.setCustomData(record.first, null).node(record.first).customData, null);
});
