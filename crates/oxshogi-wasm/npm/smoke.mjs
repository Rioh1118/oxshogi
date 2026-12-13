// 作った tgz を別のパッケージに入れ、名前 `oxshogi` で読めて、同期で初期化して呼べることを見る（`scripts/pack-wasm.sh`）。
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { importRecord, initSync } from "oxshogi";

const wasm = fileURLToPath(import.meta.resolve("oxshogi/oxshogi_wasm_bg.wasm"));
initSync({ module: readFileSync(wasm) });

const detected = importRecord("手合割：平手\n   1 ７六歩(77)\n");
assert.equal(detected.format, "KIF");
assert.equal(detected.record.nodes().length, 2);
console.log("the package oxshogi loads and reads a record");
