// README の性能の表にある、WASM と tsshogi の値を測る。
//
//   bash scripts/build-wasm.sh
//   npm ci --prefix crates/oxshogi-wasm/bench
//   node crates/oxshogi-wasm/bench/operations.mjs
//
// ネイティブの値は `cargo bench -p oxshogi --bench operations` で、同じ操作と入力を使って測る。
// 実行環境の負荷の変化が両方に同じように影響するように、WASM と tsshogi を交互に測り、1回あたりの時間の中央値を比べる。
//
// 入力は、このリポジトリのために作った棋譜（docs/test-data-sources.md の「自作の題材」）と、ここで生成する棋譜だけにする。
// tsshogi は npm のパッケージを呼ぶだけで、コードを写さない。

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

// 玉の往復を `plies` 手続けた USI を作る。`benches/operations.rs` と同じ手にする。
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

// `ImportedRecord` の `free()` は、中の `Record` を解放しない。同期の処理が続く間は GC の後処理も実行されないため、
// `Record` も解放しないと、WASM のメモリが増え続けて測定の結果が遅くなる。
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

// 2つのライブラリの結果が異なれば、測定せずに終了する。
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

// 結果を代入し、呼び出しが最適化で削除されるのを防ぐ。
let sink;
// `SAMPLE_MS` を超えるまで繰り返し、1回あたりの時間をナノ秒で返す。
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
  // 最初の測定は、JIT と WASM の最適化が終わっていないため使わない。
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
