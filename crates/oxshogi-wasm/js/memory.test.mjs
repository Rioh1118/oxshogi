// 使い終えた棋譜とカーソルのメモリが、GC か `free()` で解放されることのテスト。
//
// WASM のメモリは縮まないため、作成と破棄を繰り返してもメモリが増えないことを検査する。
// この方法で解放の漏れを見つけられることは、オブジェクトを保持するとメモリが増えることで検査する。

import assert from "node:assert/strict";
import { test } from "node:test";
import { setFlagsFromString } from "node:v8";
import { runInNewContext } from "node:vm";
import { readFileSync } from "node:fs";
import { importKIF, Record, RecordCursor, wasm } from "./load.mjs";

setFlagsFromString("--expose-gc");
const gc = globalThis.gc ?? runInNewContext("gc");

const kingMoves = [
  { from: { file: 5, rank: 9 }, to: { file: 5, rank: 8 }, promote: false, color: "black", pieceType: "king" },
  { from: { file: 5, rank: 1 }, to: { file: 5, rank: 2 }, promote: false, color: "white", pieceType: "king" },
  { from: { file: 5, rank: 8 }, to: { file: 5, rank: 9 }, promote: false, color: "black", pieceType: "king" },
  { from: { file: 5, rank: 2 }, to: { file: 5, rank: 1 }, promote: false, color: "white", pieceType: "king" },
];

// `FinalizationRegistry` の処理は GC の後の別のタスクで実行されるため、イベントループを進める。
async function collect() {
  for (let i = 0; i < 5; i++) {
    gc();
    await new Promise((resolve) => setImmediate(resolve));
  }
}

test("版とカーソルを大量に作って捨てても、WASM のメモリが増え続けない", async (t) => {
  let record = new Record();
  let last = record.first;
  for (let ply = 0; ply < 300; ply++) {
    const appended = record.appendAfter(last, kingMoves[ply % kingMoves.length]);
    record = appended.record;
    last = appended.node;
  }

  let created = 0;
  let finalized = 0;
  const registry = new FinalizationRegistry(() => {
    finalized++;
  });
  const held = [];
  // 300 手の棋譜と、末端まで進めたカーソルを `count` 組作る。
  async function round(count, keep) {
    for (let i = 0; i < count; i++) {
      const version = record.setComment(last, `コメント ${i}`);
      const cursor = new RecordCursor(version);
      cursor.goto(version, 300);
      registry.register(version, undefined);
      registry.register(cursor, undefined);
      created += 2;
      if (keep) held.push(version, cursor);
    }
    await collect();
    return wasm.memory.buffer.byteLength;
  }

  const count = 2000;
  const warmed = await round(count, false);
  const sizes = [];
  for (let i = 0; i < 5; i++) sizes.push(await round(count, false));
  const kept = [];
  for (let i = 0; i < 2; i++) kept.push(await round(count, true));

  t.diagnostic(`memory bytes: after warm-up ${warmed}, discarding ${sizes.join(" ")}, keeping ${kept.join(" ")}`);
  t.diagnostic(`finalized ${finalized} of ${created} objects (${held.length} still held)`);
  for (const size of sizes) assert.equal(size, warmed);
  assert.ok(kept[1] > warmed, "持ち続けた版でメモリが増えない。測り方が解放を見分けられていない");
  // 最後の数個は、まだ変数から参照されていることがある。
  assert.ok(finalized >= created - held.length - 10, `${finalized} / ${created - held.length}`);
});

// 読み直した棋譜は、前の棋譜とデータを共有しない。GC は WASM のメモリの量を考慮しないため、前の棋譜はすぐには解放されない。
test("読んだ版と読んだ値の free() を呼べば、別の棋譜を何度読み直しても、GC を待たずに WASM のメモリが増えない", () => {
  const texts = ["Shogidokoro.kifu", "commented_game.kif"].map((name) =>
    readFileSync(new URL(`../../oxshogi/data/tests/kif/${name}`, import.meta.url), "utf8"),
  );
  const held = [];
  function round(rounds, keep) {
    for (let i = 0; i < rounds; i++) {
      const imported = importKIF(texts[i % texts.length]);
      const record = imported.record;
      assert.ok(record.nodes().length > 1);
      if (keep) {
        held.push(imported, record);
      } else {
        record.free();
        imported.free();
      }
    }
    return wasm.memory.buffer.byteLength;
  }

  const warmed = round(50, false);
  const freed = [];
  for (let i = 0; i < 4; i++) freed.push(round(500, false));
  const kept = round(500, true);
  for (const value of held) value.free();

  for (const size of freed) assert.equal(size, warmed, `memory bytes: after warm-up ${warmed}, freeing ${freed.join(" ")}`);
  assert.ok(kept > warmed, "持ち続けた版でメモリが増えない。測り方が解放を見分けられていない");
});
