// 版のオブジェクトの解放を JS の GC に任せられること（#19、docs/decisions.md の 1）。
// wasm-bindgen が書き出す `FinalizationRegistry` が、GC が集めた版の Rust の側を解放する。手で `free` を呼ばない。
//
// WASM のメモリは縮まないので、解放されたかは「作って捨てる回を繰り返しても、メモリが増えない」で見る。
// 比べに、同じ数の版を持ち続けた回ではメモリが増えることも見る（測り方が鈍くないこと）。
import assert from "node:assert/strict";
import { test } from "node:test";
import { setFlagsFromString } from "node:v8";
import { runInNewContext } from "node:vm";
import { Record, RecordCursor, wasm } from "./load.mjs";

setFlagsFromString("--expose-gc");
const gc = globalThis.gc ?? runInNewContext("gc");

const kingMoves = [
  { from: { file: 5, rank: 9 }, to: { file: 5, rank: 8 }, promote: false, color: "black", pieceType: "king" },
  { from: { file: 5, rank: 1 }, to: { file: 5, rank: 2 }, promote: false, color: "white", pieceType: "king" },
  { from: { file: 5, rank: 8 }, to: { file: 5, rank: 9 }, promote: false, color: "black", pieceType: "king" },
  { from: { file: 5, rank: 2 }, to: { file: 5, rank: 1 }, promote: false, color: "white", pieceType: "king" },
];

// FinalizationRegistry の後始末は GC の後の別の task で走るので、間に event loop を回す。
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
  // 300 手の棋譜の末端にコメントを書いた版と、末端まで進めたカーソルを `count` 組作る。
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
  // 捨てた分（作った数から持っている数を引いた数）のほぼ全部が集められた。末尾の数個は手元の変数がまだ持ちうる。
  assert.ok(finalized >= created - held.length - 10, `${finalized} / ${created - held.length}`);
});
