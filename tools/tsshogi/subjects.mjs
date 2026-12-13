// 題材の棋譜（crates/oxshogi/data/tests/）を tsshogi で読む。#1 の棋譜の正解（write-golden.mjs）と、
// 関数ごとの正解の棋譜の入力（calls/record.mjs）が同じ読み方を使う。

import { readFileSync, readdirSync } from "node:fs";
import { dirname, join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { importCSA, importJKFString, importKI2, importKIF } from "tsshogi";

const here = dirname(fileURLToPath(import.meta.url));
export const crateData = join(here, "..", "..", "crates", "oxshogi", "data");
const inputRoot = join(crateData, "tests");

const importers = {
  kif: importKIF,
  kifu: importKIF,
  ki2: importKI2,
  ki2u: importKI2,
  csa: importCSA,
  json: importJKFString,
};

// tsshogi は文字列を受け取り、文字コードは呼び出し側が決める。Rust のテストも同じ規則で文字列にするので、
// 比べるのは読み手だけになる。UTF-8 として読めなければ Shift_JIS とする。
function decode(bytes) {
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return new TextDecoder("shift_jis").decode(bytes);
  }
}

function listInputs(dir) {
  return readdirSync(dir, { withFileTypes: true })
    .flatMap((entry) => {
      const path = join(dir, entry.name);
      if (entry.isDirectory()) {
        return listInputs(path);
      }
      const dot = entry.name.lastIndexOf(".");
      return dot >= 0 && Object.hasOwn(importers, entry.name.slice(dot + 1)) ? [path] : [];
    })
    .sort();
}

// 題材ごとに、`data/tests/` からの相対パス（`/` 区切り）と、上の規則で文字列にした中身。
export function readSubjectTexts() {
  return listInputs(inputRoot).map((path) => ({
    input: relative(inputRoot, path).split(sep).join("/"),
    text: decode(readFileSync(path)),
  }));
}

// 題材ごとに、`data/tests/` からの相対パス（`/` 区切り）と、読んだ棋譜か読めなかったときのエラー。
export function readSubjects() {
  return readSubjectTexts().map(({ input, text }) => ({ input, record: importers[input.split(".").pop()](text) }));
}
