// tsshogi の helpers/time・color・piece・direction・square・errors・move・hand・board・position・text・record・kakinoki・csa・jkf・detect の関数と中身と、崩した棋譜を読む呼び出しを、入力の組ごとに呼び、
// 結果を crates/oxshogi/data/tsshogi-calls/<モジュール>.json に書き出す。cargo test はこれを Node なしで読み、
// 同じ呼び出しを Rust で行って比べる。形と置き場の理由は docs/decisions.md の判断ログ。
//
// 呼び出しの表は calls/<モジュール>.mjs、入力の組は calls/inputs.mjs、値の書き方は calls/encode.mjs にある。

import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import errors from "./calls/errors.mjs";
import color from "./calls/color.mjs";
import piece from "./calls/piece.mjs";
import direction from "./calls/direction.mjs";
import square from "./calls/square.mjs";
import board from "./calls/board.mjs";
import hand from "./calls/hand.mjs";
import move from "./calls/move.mjs";
import position, { randomInputs as positionRandomInputs } from "./calls/position.mjs";
import jishogi from "./calls/jishogi.mjs";
import positionEdit from "./calls/position-edit.mjs";
import record from "./calls/record.mjs";
import recordCursor from "./calls/record-cursor.mjs";
import recordEdit from "./calls/record-edit.mjs";
import recordUsi, { randomInputs as recordUsiRandomInputs } from "./calls/record-usi.mjs";
import recordRepetition from "./calls/record-repetition.mjs";
import recordUsen, { randomInputs as recordUsenRandomInputs } from "./calls/record-usen.mjs";
import recordMerge from "./calls/record-merge.mjs";
import text from "./calls/text.mjs";
import pv from "./calls/pv.mjs";
import kakinoki from "./calls/kakinoki.mjs";
import csa from "./calls/csa.mjs";
import jkf from "./calls/jkf.mjs";
import detect from "./calls/detect.mjs";
import time from "./calls/time.mjs";
import brokenRecords, { randomInputs as brokenRecordsRandomInputs } from "./calls/broken-records.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const outputRoot = join(here, "..", "..", "crates", "oxshogi", "data", "tsshogi-calls");

const tsshogiVersion = JSON.parse(
  readFileSync(join(here, "node_modules", "tsshogi", "package.json"), "utf8"),
).version;

// 今の手の呼び出し（calls/record-cursor.mjs）と編集の呼び出し（calls/record-edit.mjs）と USI の読み書きの呼び出し
// （calls/record-usi.mjs）と千日手の呼び出し（calls/record-repetition.mjs）は tsshogi の record モジュールの名前なので、
// record.json に並べる。
// 持将棋の呼び出し（calls/jishogi.mjs）と局面の編集の呼び出し（calls/position-edit.mjs）は position モジュールの
// 名前なので、position.json に並べる。
const modules = {
  errors,
  time,
  color,
  piece,
  direction,
  square,
  board,
  hand,
  move,
  position: { ...position, ...jishogi, ...positionEdit },
  // 読み筋の呼び出し（calls/pv.mjs）は tsshogi の text モジュールの名前なので、text.json に並べる。
  text: { ...text, ...pv },
  record: { ...record, ...recordCursor, ...recordEdit, ...recordUsi, ...recordRepetition },
  kakinoki,
  csa,
  jkf,
  detect,
  // USEN の読み書きの呼び出し（calls/record-usen.mjs）。record モジュールの名前だが、record.json を大きくしないよう別のファイルに置く。
  "record-usen": recordUsen,
  // 合流と切り出しの呼び出し（calls/record-merge.mjs）。受ける側の木を結果に書くので、別のファイルに置く。
  "record-merge": recordMerge,
  // 崩した KIF・KI2・CSA を読む呼び出し（#88 の段3）。kakinoki・csa と同じ名前の呼び出しを、別のファイルに置く。
  "broken-records": brokenRecords,
};
// 乱数で作った入力を使うモジュールは、種と件数を正解のファイルに `random` として書く（calls/random.mjs）。
const randomInputs = {
  position: positionRandomInputs,
  record: recordUsiRandomInputs,
  "record-usen": recordUsenRandomInputs,
  "broken-records": brokenRecordsRandomInputs,
};

// 呼び出し1つを1行にする。全部を字下げすると読む行が増え、1行に詰めると差分で何が変わったかを読めない。
function formatModule(module, calls, random) {
  const blocks = Object.entries(calls).map(
    ([name, entries]) =>
      `    ${JSON.stringify(name)}: [\n${entries.map((e) => `      ${JSON.stringify(e)}`).join(",\n")}\n    ]`,
  );
  return (
    `{\n  "tsshogi": ${JSON.stringify(tsshogiVersion)},\n  "module": ${JSON.stringify(module)},\n` +
    (random === undefined ? "" : `  "random": ${JSON.stringify(random)},\n`) +
    `  "calls": {\n${blocks.join(",\n")}\n  }\n}\n`
  );
}

rmSync(outputRoot, { recursive: true, force: true });
mkdirSync(outputRoot, { recursive: true });
for (const [module, calls] of Object.entries(modules)) {
  writeFileSync(join(outputRoot, `${module}.json`), formatModule(module, calls, randomInputs[module]));
}
