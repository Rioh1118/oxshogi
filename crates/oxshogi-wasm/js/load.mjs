// テストが WASM を同期で初期化して読む。vitest の setupFiles からも同じ `initSync` で初期化できる（要件 18）。
import { readFileSync } from "node:fs";
import * as oxshogi from "../pkg/oxshogi_wasm.js";

export const wasm = oxshogi.initSync({
  module: readFileSync(new URL("../pkg/oxshogi_wasm_bg.wasm", import.meta.url)),
});
export * from "../pkg/oxshogi_wasm.js";
