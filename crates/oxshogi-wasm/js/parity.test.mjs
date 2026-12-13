// docs/parity.md の「JS の名前」の列に書いた名前が、全部 WASM のパッケージにあることを見る。
// 関数とクラスは読み込んだモジュールで、メンバーはクラスの prototype で、型は型定義（pkg/oxshogi_wasm.d.ts）で引く。

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import * as api from "./load.mjs";
import { parityRows } from "./golden.mjs";

const declarations = readFileSync(new URL("../pkg/oxshogi_wasm.d.ts", import.meta.url), "utf8");

function exists(name) {
  const [owner, member] = name.split(".");
  if (member !== undefined) {
    return typeof api[owner] === "function" && member in api[owner].prototype;
  }
  if (typeof api[name] === "function") return true;
  return new RegExp(`^export (type|interface) ${name}\\b`, "m").test(declarations);
}

const missing = (rows) =>
  rows.flatMap((row) => (Array.isArray(row.js) ? row.js.filter((name) => !exists(name)).map((name) => `${row.name}: ${name}`) : []));

test("表の JS の名前が全部パッケージにある", (t) => {
  const rows = parityRows();
  // 表の読みが壊れて0行になったことを「無い名前が無い」と読ませないための下限。
  assert.ok(rows.length >= 300, String(rows.length));
  const exposed = rows.filter((row) => Array.isArray(row.js));
  const reasons = Object.groupBy(
    rows.filter((row) => !Array.isArray(row.js)),
    (row) => row.js,
  );
  t.diagnostic(`出す ${exposed.length} 行、出さない ${rows.length - exposed.length} 行`);
  for (const [reason, reasonRows] of Object.entries(reasons)) t.diagnostic(`${reason}: ${reasonRows.length} 行`);
  assert.ok(exposed.length >= 150, String(exposed.length));
  assert.deepEqual(missing(rows), []);
});

test("パッケージに無い名前を書くと見つかる", () => {
  const rows = [
    { name: "x", js: ["importNothing"] },
    { name: "y", js: ["Record.nothing", "NoSuchType", "Record.merge", "JKF", "Record"] },
    { name: "z", js: "出さない（値の計算）" },
  ];
  assert.deepEqual(missing(rows), ["x: importNothing", "y: Record.nothing", "y: NoSuchType"]);
});
