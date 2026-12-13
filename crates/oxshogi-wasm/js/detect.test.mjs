// 形式の判定を Node から呼ぶ。
import assert from "node:assert/strict";
import { test } from "node:test";
import { detectRecordFormat } from "./load.mjs";

test("detectRecordFormat は形式の名前の文字列を返す", () => {
  assert.equal(detectRecordFormat("position startpos moves 7g7f"), "USI");
  assert.equal(detectRecordFormat("lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1"), "SFEN");
  assert.equal(detectRecordFormat("手合割：平手\n   1 ７六歩(77)\n"), "KIF");
  assert.equal(detectRecordFormat("▲７六歩    △３四歩\n"), "KI2");
  assert.equal(detectRecordFormat("V2.2\nPI\n+\n+7776FU\n"), "CSA");
  assert.equal(detectRecordFormat('{"header":{},"moves":[{}]}'), "JKF");
});
