// README の性能の表の、WASM（oxshogi の npm のパッケージ）と tsshogi の列を測る。
//
//   bash scripts/build-wasm.sh
//   npm ci --prefix crates/oxshogi-wasm/bench
//   node crates/oxshogi-wasm/bench/operations.mjs
//
// ネイティブの列は `cargo bench -p oxshogi --bench operations` で、同じ操作を同じ入力と同じ測り方で測る。
// WASM と tsshogi は同じプロセスで交互に測り、1回あたりの時間の中央値を出す。台の揺れが両方に同じように乗る。
//
// 入力は権利の明らかなものだけにする。自作の棋譜（docs/test-data-sources.md の「自作の題材」）と、
// ここで作る棋譜。tsshogi は npm から入れて呼ぶだけで、コードを写さない。

import { readFileSync } from "node:fs";
import * as tsshogi from "tsshogi";
import * as oxshogi from "../pkg/oxshogi_wasm.js";

oxshogi.initSync({
  module: readFileSync(new URL("../pkg/oxshogi_wasm_bg.wasm", import.meta.url)),
});

const SAMPLES = 15;
const SAMPLE_MS = 200;
const LONG_PLIES = 10_000;

function decodeShiftJis(url) {
  return new TextDecoder("shift_jis").decode(readFileSync(url));
}

// 玉を行き来させる手を `plies` 手続けた USI。ネイティブの側（benches/operations.rs）と同じ手。
function kingShuffleUsi(plies) {
  const cycle = ["5i4h", "5a4b", "4h5i", "4b5a"];
  const moves = Array.from({ length: plies }, (_, i) => cycle[i % cycle.length]);
  return `position startpos moves ${moves.join(" ")}`;
}

function oxshogiRecordOf(imported) {
  const { record } = imported;
  imported.free();
  return record;
}

// 読んだ値と、その中の棋譜の両方を解放する。`ImportedRecord` の `free()` だけでは棋譜が残り、同期の繰り返しの間は
// GC の後始末も走らないので、WASM のメモリが伸び続けて1回の時間も伸びる（npm の README の「使い終えた棋譜のメモリ」）。
function freeImported(imported) {
  imported.record.free();
  imported.free();
}

function tsshogiRecordOf(result) {
  if (result instanceof Error) {
    throw result;
  }
  return result;
}

const game = decodeShiftJis(
  new URL("../../oxshogi/data/tests/kif/commented_game.kif", import.meta.url),
);
const gameRecord = oxshogiRecordOf(oxshogi.importKIF(game));
const gameCursor = new oxshogi.RecordCursor(gameRecord);
gameCursor.goto(gameRecord, Number.MAX_SAFE_INTEGER);
const gameUsi = gameCursor.usi(gameRecord);
gameCursor.free();
const longUsi = kingShuffleUsi(LONG_PLIES);
const longRecord = oxshogiRecordOf(oxshogi.importUSI(longUsi));
const longKif = oxshogi.exportKIF(longRecord);
longRecord.free();

const GAME_PLIES = gameUsi.split(" ").length - 3;
const tsGameRecord = tsshogiRecordOf(tsshogi.importKIF(game));

// 2つのライブラリが同じ仕事をしなければ、測らずに止まる。読んだ棋譜は本譜の末端の USI で、書いた文字列はそのもので比べる。
function tsshogiUsiAtEnd(record) {
  record.goto(Number.MAX_SAFE_INTEGER);
  return record.getUSI();
}
const checks = [
  ["KIF を読む", tsshogiUsiAtEnd(tsshogiRecordOf(tsshogi.importKIF(game))), gameUsi],
  ["USI を読む", tsshogiUsiAtEnd(tsshogiRecordOf(tsshogi.Record.newByUSI(gameUsi))), gameUsi],
  ["長い KIF を読む", tsshogiUsiAtEnd(tsshogiRecordOf(tsshogi.importKIF(longKif))), longUsi],
  ["KIF を書く", tsshogi.exportKIF(tsGameRecord), oxshogi.exportKIF(gameRecord)],
  ["KI2 を書く", tsshogi.exportKI2(tsGameRecord), oxshogi.exportKI2(gameRecord)],
];
for (const [name, read, expected] of checks) {
  if (read !== expected) {
    throw new Error(`${name}: tsshogi と oxshogi で結果が違う`);
  }
}

const operations = [
  {
    name: `KIF を読む（${GAME_PLIES} 手、コメントつき）`,
    oxshogi: () => freeImported(oxshogi.importKIF(game)),
    tsshogi: () => tsshogi.importKIF(game),
  },
  {
    name: "KIF を書く（同じ棋譜）",
    oxshogi: () => oxshogi.exportKIF(gameRecord),
    tsshogi: () => tsshogi.exportKIF(tsGameRecord),
  },
  {
    name: "KI2 を書く（同じ棋譜）",
    oxshogi: () => oxshogi.exportKI2(gameRecord),
    tsshogi: () => tsshogi.exportKI2(tsGameRecord),
  },
  {
    name: "USI の position を読む（同じ手順）",
    oxshogi: () => freeImported(oxshogi.importUSI(gameUsi)),
    tsshogi: () => tsshogi.Record.newByUSI(gameUsi),
  },
  {
    name: `KIF を読む（${LONG_PLIES.toLocaleString("en-US")} 手）`,
    oxshogi: () => freeImported(oxshogi.importKIF(longKif)),
    tsshogi: () => tsshogi.importKIF(longKif),
  },
];

// 1つの標本: `SAMPLE_MS` を超えるまで繰り返し、1回あたりの ns を返す。返す値は外へ置き、呼び出しを消させない。
let sink;
function sample(run) {
  let iterations = 0;
  const start = process.hrtime.bigint();
  let elapsed = 0n;
  const budget = BigInt(SAMPLE_MS) * 1_000_000n;
  while (elapsed < budget) {
    sink = run();
    iterations += 1;
    elapsed = process.hrtime.bigint() - start;
  }
  return Number(elapsed) / iterations;
}

function median(values) {
  const sorted = [...values].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 1 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

function formatMicros(ns) {
  const micros = ns / 1000;
  return micros >= 100 ? micros.toFixed(0) : micros.toFixed(1);
}

console.log(`Node ${process.version}`);
console.log("| 操作 | oxshogi（WASM） | tsshogi | 比（tsshogi ÷ WASM） |");
console.log("| --- | --- | --- | --- |");
for (const operation of operations) {
  // 1標本ずつ捨てて温める。JIT と WASM の層の切り替えが済んでから測る。
  sample(operation.oxshogi);
  sample(operation.tsshogi);
  const times = { oxshogi: [], tsshogi: [] };
  for (let i = 0; i < SAMPLES; i += 1) {
    times.oxshogi.push(sample(operation.oxshogi));
    times.tsshogi.push(sample(operation.tsshogi));
  }
  const ox = median(times.oxshogi);
  const ts = median(times.tsshogi);
  console.log(
    `| ${operation.name} | ${formatMicros(ox)} µs | ${formatMicros(ts)} µs | ${(ts / ox).toFixed(1)} |`,
  );
}
gameRecord.free();
