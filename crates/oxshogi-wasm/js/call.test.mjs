// Node から、WASM を同期で初期化して関数を呼ぶ。vitest からも同じ `initSync` で初期化できる（要件 18）。
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { detectRecordFormat, initSync } from "../pkg/oxshogi_wasm.js";

initSync({ module: readFileSync(new URL("../pkg/oxshogi_wasm_bg.wasm", import.meta.url)) });

assert.equal(detectRecordFormat("position startpos moves 7g7f"), "USI");
assert.equal(detectRecordFormat("lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1"), "SFEN");
assert.equal(detectRecordFormat("手合割：平手\n   1 ７六歩(77)\n"), "KIF");
assert.equal(detectRecordFormat("▲７六歩    △３四歩\n"), "KI2");
assert.equal(detectRecordFormat("V2.2\nPI\n+\n+7776FU\n"), "CSA");
assert.equal(detectRecordFormat('{"header":{},"moves":[{}]}'), "JKF");
console.log("ok: detectRecordFormat");
