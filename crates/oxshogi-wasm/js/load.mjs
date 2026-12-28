// 要件 18: WASM を同期で初期化する。vitest の `setupFiles` でも同じ方法を使える。

import { readFileSync } from "node:fs";
import * as oxshogi from "../pkg/oxshogi_wasm.js";

export const wasm = oxshogi.initSync({
  module: readFileSync(new URL("../pkg/oxshogi_wasm_bg.wasm", import.meta.url)),
});
export * from "../pkg/oxshogi_wasm.js";
