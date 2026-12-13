// 題材の KIF・KI2・CSA を、種を固定した乱数で崩した文字列（#88 の段3）。tsshogi の読み手に流し、読めた木か
// 読めなかったときのエラーを正解に書く。
//
// 崩す元は2つ。題材の棋譜と、`calls/kakinoki.mjs`・`calls/csa.mjs` の作った入力（小さく、題材に無い形を持つ）。
// 題材を崩した入力は、崩した文字列そのものでなく、題材のパスと崩し方（`{ subject, edits }`）で書く。崩した文字列を
// 全部書くと、題材の中身を何度も写すことになる。Rust は題材を同じ規則（`subjects.mjs`）で文字列にし、同じ崩し方を
// 当てる。崩し方の1つは [位置, 消す字の数, 差し込む文字列]。位置と数は字（コードポイント）で数える。
// 作った入力を崩した入力は、崩した文字列をそのまま書く。

import { importCSA, importKI2, importKIF } from "tsshogi";
import { encode, entry } from "./encode.mjs";
import { createRandom, seedOf } from "./random.mjs";
import { csaInputs } from "./csa.mjs";
import { ki2Inputs, kifInputs } from "./kakinoki.mjs";
import { readSubjectTexts } from "../subjects.mjs";

// 題材1つあたりの崩した入力の数は、崩す前の題材を読んだ木の大きさで割って決める。正解の大きさの予算
// （docs/decisions.md の「崩した棋譜を正解に足したこと」）に収めつつ、小さな題材（見出しと開始局面が主）を多く崩す。
export const brokenRecordSettings = {
  seed: seedOf(process.env.OXSHOGI_RANDOM_SEED),
  bytesPerSubject: 64000,
  minInputsPerSubject: 4,
  maxInputsPerSubject: 32,
  inputsPerCraftedInput: 4,
  maxEditsPerInput: 4,
};

// 拡張子ごとの、tsshogi の読み手の名前（正解の呼び出しの名前）と関数。
const importers = {
  kif: ["importKIF", importKIF],
  kifu: ["importKIF", importKIF],
  ki2: ["importKI2", importKI2],
  ki2u: ["importKI2", importKI2],
  csa: ["importCSA", importCSA],
};
const importerOf = (input) => importers[input.split(".").pop()];

// 差し込む語。KIF・KI2・CSA の記号と語、数の端の値、改行と空白。`toString` などの `Object.prototype` の名前は、
// tsshogi が関数を返し Rust の型で表せないので入れない（DIFF-019）。
const tokens = [
  "同", "成", "不成", "打", "右", "左", "直", "上", "引", "寄", "+", "-", "%TORYO", "%CHUDAN", "変化：", "手数",
  "99999999999999999999", "-1", "0", "4294967296", "１", "９", "十", "\n", "\r\n", "\r", " ", "　", "\t", "*", "#",
  "まで", "手で", "先手", "後手", "下手", "上手", "手合割：", "平手", "香落ち", "その他", "先手の持駒：", "なし",
  "P1", "PI", "P+", "P-", "00", "99", "FU", "OU", "TO", "AL", "'", "'*", "$", "T", "N+", "N-", "V2.2", "/", ",",
  "(", ")", "（", "）", "▲", "△", "☗", "☖", "▼", "▽", "歩", "玉", "と", "龍", "竜", "馬", "&", "：", ":",
  "｜", "|", "+---------------------------+", "*", "**", "\u0000", "﻿",
];

// 1字の置き換えに使う字。印字できる ASCII、ひらがなと漢字の範囲、棋譜の数字と駒の字。
const pieceChars = [..."１２３４５６７８９一二三四五六七八九歩香桂銀金角飛玉王と杏圭全馬龍竜同成打▲△ ・v"];
function randomChar(random) {
  switch (random.below(3)) {
    case 0:
      return String.fromCodePoint(0x20 + random.below(0x5f));
    case 1:
      return String.fromCodePoint(0x3041 + random.below(0x6000));
    default:
      return random.pick(pieceChars);
  }
}

// 崩し方を1つ決める。消す、語を差し込む、1字を替える、切り詰める、行を複製する。
function randomEdit(random, chars) {
  const length = chars.length;
  switch (random.below(5)) {
    case 0:
      return length === 0 ? null : [random.below(length), 1 + random.below(40), ""];
    case 1:
      return [random.below(length + 1), 0, random.pick(tokens)];
    case 2:
      return length === 0 ? null : [random.below(length), 1, randomChar(random)];
    case 3: {
      if (length === 0) {
        return null;
      }
      const at = random.below(length);
      return [at, length - at, ""];
    }
    default: {
      if (length === 0) {
        return null;
      }
      const at = random.below(length);
      // `lastIndexOf` の位置に -1 を渡すと末尾から探すので、1行目は 0 にする。
      const start = at === 0 ? 0 : chars.lastIndexOf("\n", at - 1) + 1;
      const newline = chars.indexOf("\n", at);
      const end = newline < 0 ? length : newline;
      return [start, 0, chars.slice(start, end).join("") + "\n"];
    }
  }
}

// 崩し方を順に当てる。Rust の側（tests/tsshogi_calls/broken_records.rs）が同じ当て方をする。
export function applyEdits(text, edits) {
  const chars = [...text];
  for (const [at, removed, inserted] of edits) {
    chars.splice(at, removed, ...inserted);
  }
  return chars.join("");
}

function inputCount(input, text) {
  const { bytesPerSubject, minInputsPerSubject, maxInputsPerSubject } = brokenRecordSettings;
  const size = JSON.stringify(encode(importerOf(input)[1](text))).length;
  return Math.min(maxInputsPerSubject, Math.max(minInputsPerSubject, Math.floor(bytesPerSubject / size)));
}

const subjects = readSubjectTexts().filter(({ input }) => Object.hasOwn(importers, input.split(".").pop()));

// 1〜maxEditsPerInput 回崩す。崩し方と、崩した文字列。
function breakText(random, text) {
  const edits = [];
  let chars = [...text];
  const count = 1 + random.below(brokenRecordSettings.maxEditsPerInput);
  for (let i = 0; i < count; i++) {
    const edit = randomEdit(random, chars);
    if (edit) {
      edits.push(edit);
      chars = [...applyEdits(chars.join(""), [edit])];
    }
  }
  return { edits, text: chars.join("") };
}

const random = createRandom(brokenRecordSettings.seed);
const calls = { importKIF: [], importKI2: [], importCSA: [] };
for (const { input, text } of subjects) {
  const [name, importer] = importerOf(input);
  for (let i = inputCount(input, text); i > 0; i--) {
    const broken = breakText(random, text);
    calls[name].push(entry(undefined, [{ subject: input, edits: broken.edits }], () => importer(broken.text)));
  }
}
for (const [name, importer, inputs] of [
  ["importKIF", importKIF, kifInputs],
  ["importKI2", importKI2, ki2Inputs],
  ["importCSA", importCSA, csaInputs],
]) {
  for (const input of inputs) {
    for (let i = 0; i < brokenRecordSettings.inputsPerCraftedInput; i++) {
      const broken = breakText(random, input).text;
      calls[name].push(entry(undefined, [broken], () => importer(broken)));
    }
  }
}

export const randomInputs = brokenRecordSettings;
export default calls;
