// js-names.json で公開すると決めた名前が、全部 WASM のパッケージにあることのテスト。

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import * as api from "./load.mjs";
import { jsNames } from "./expected.mjs";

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

test("JS に出すと書いた名前が全部パッケージにある", (t) => {
  const { names: rows, reasons: reasonTexts } = jsNames();
  // 一覧を読めずに 0 件になっても、テストが通るのを防ぐ。
  assert.ok(rows.length >= 290, String(rows.length));
  const exposed = rows.filter((row) => Array.isArray(row.js));
  const reasons = Object.groupBy(
    rows.filter((row) => !Array.isArray(row.js)),
    (row) => row.js,
  );
  t.diagnostic(`出す ${exposed.length} 行、出さない ${rows.length - exposed.length} 行`);
  for (const [reason, reasonRows] of Object.entries(reasons)) t.diagnostic(`${reason}: ${reasonRows.length} 行`);
  assert.ok(exposed.length >= 150, String(exposed.length));
  assert.deepEqual(missing(rows), []);
  // 公開しない理由は、`reasons` に説明のあるものだけを使える。
  const unexplained = rows.filter(
    (row) => !Array.isArray(row.js) && !Object.keys(reasonTexts).some((reason) => row.js === `出さない（${reason}）`),
  );
  assert.deepEqual(unexplained, []);
});

test("パッケージに無い名前を書くと見つかる", () => {
  const rows = [
    { name: "x", js: ["importNothing"] },
    { name: "y", js: ["Record.nothing", "NoSuchType", "Record.merge", "JKF", "Record"] },
    { name: "z", js: "出さない（値の計算）" },
  ];
  assert.deepEqual(missing(rows), ["x: importNothing", "y: Record.nothing", "y: NoSuchType"]);
});
