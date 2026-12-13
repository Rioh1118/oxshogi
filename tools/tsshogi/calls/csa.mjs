import {
  Color,
  InitialPositionSFEN,
  Position,
  RecordMetadataKey,
  SpecialMoveType,
  anySpecialMove,
  exportCSA,
  formatCSAMove,
  getCSASpecialMoveName,
  getSpecialMoveByName,
  importCSA,
  parseCSAMove,
  specialMove,
} from "tsshogi";
import { entry, fn, treeOf } from "./encode.mjs";
import { exportRecords } from "./export-records.mjs";
import { moves, sampleMoves } from "./inputs.mjs";
import { records, recordOfTree } from "./record.mjs";
import { shapeCsaInputs, shapeRecords } from "./shapes.mjs";

const colors = Object.values(Color);

// CSA の特殊な手の全部の語と、語でない文字列。JKF の特殊な手の語のうち CSA に無いもの（`MATTA`・`ERROR`）と、
// 取り込んだ読み手が足した `FUUJITE` も並べる。
const names = [
  "CHUDAN",
  "TORYO",
  "MAX_MOVES",
  "JISHOGI",
  "HIKIWAKE",
  "SENNICHITE",
  "TSUMI",
  "FUZUMI",
  "TIME_UP",
  "ILLEGAL_MOVE",
  "+ILLEGAL_ACTION",
  "-ILLEGAL_ACTION",
  "KACHI",
  "MATTA",
  "ERROR",
  "FUUJITE",
  "",
  "toryo",
  "%TORYO",
  "封じ手",
];

const specialMoves = [...Object.values(SpecialMoveType).map(specialMove), ...["封じ手", "", "TORYO"].map(anySpecialMove)];

// CSA の読み手。題材の棋譜（`data/tests/csa/`）は棋譜の正解（`data/tsshogi/`）にあり、棋譜の差分テストが比べる。
// ここは、題材に無い形を作った入力で呼ぶ。読めなかったときはエラーの name・message・data を比べる。
//
// 次の入力は並べない。tsshogi と違う結果を返すと決め、件のテストが受け持つ。
// - `$EVENT` の行。Rust は棋戦に入れる（DIFF-011）
// - `$toString` などの `Object.prototype` の名前の見出しのキー（DIFF-019）
const lines = (...rows) => rows.join("\n");
const header = lines("V2.2", "N+先手の名前", "N-後手の名前", "PI", "+");
const specialWords = [
  "CHUDAN",
  "TORYO",
  "MAX_MOVES",
  "JISHOGI",
  "HIKIWAKE",
  "SENNICHITE",
  "TSUMI",
  "FUZUMI",
  "TIME_UP",
  "ILLEGAL_MOVE",
  "+ILLEGAL_ACTION",
  "-ILLEGAL_ACTION",
  "KACHI",
  "MATTA",
  "FUUJITE",
  "XYZ",
  "TORYO extra",
  "-",
  "_",
];
const fullBoard = [
  "P1-KY-KE-GI-KI-OU-KI-GI-KE-KY",
  "P2 * -HI *  *  *  *  * -KA * ",
  "P3-FU-FU-FU-FU-FU-FU-FU-FU-FU",
  "P4 *  *  *  *  *  *  *  *  * ",
  "P5 *  *  *  *  *  *  *  *  * ",
  "P6 *  *  *  *  *  *  *  *  * ",
  "P7+FU+FU+FU+FU+FU+FU+FU+FU+FU",
  "P8 * +KA *  *  *  *  * +HI * ",
  "P9+KY+KE+GI+KI+OU+KI+GI+KE+KY",
];

export const csaInputs = [
  "",
  "\n\n",
  "+",
  "-",
  "PI",
  // 見出しの全部の標準のキーと、知らないキー・値のコロン・同じキー・日本語の名前（$EVENT は DIFF-011 で外す）。
  lines(
    "'CSA encoding=UTF-8",
    "V3.0",
    "N+羽生善治",
    "N-谷川浩司",
    "$SITE:東京・将棋会館",
    "$START_TIME:2024/01/02 10:00:00",
    "$END_TIME:2024/01/02 18:00:00",
    "$TIME_LIMIT:06:00+00",
    "$TIME:600+10+0",
    "$TIME+:300+0+10",
    "$TIME-:600+0+10",
    "$OPENING:矢倉",
    "$MAX_MOVES:256",
    "$JISHOGI:27",
    "$NOTE:備考",
    "$X-CUSTOM:a:b",
    "$SITE:上書き",
    "$event:小文字",
    "PI",
    "+",
    "+7776FU",
    "T1.5",
    "-3334FU",
    "T0.005",
    "%TORYO",
    "T10",
  ),
  // 読めない見出しの形（空の値、空のキー、空の名前）。どれも読み飛ばす。
  lines("$SITE:", "$:値", "N+", "N-", "N", "$", "'", "PI", "+"),
  // 消費時間。小数・点で終わる・小数の後ろの字・とても長い数・小数の無い点・数でない後ろ。
  lines(header, "+7776FU", "T1.005", "-3334FU", "T12.", "+2726FU", "T3.14abc", "-8384FU", "T99999999999999999999999", "+2625FU", "T.5", "-8485FU", "Tx", "+6978KI", "T", "-4132KI", "T0"),
  "PI\n+\nT5\n+7776FU",
  // 特殊な指し手の全部の語と、知らない語・後ろの字。先手番と後手番の両方。
  ...specialWords.flatMap((word) => [lines(header, `%${word}`), lines(header, "+7776FU", `%${word}`, "T3")]),
  // コメント。`'*` は手のコメント、`'` は捨てる。空の `'*`、指し手の前、開始局面、続けて書いた `'*`。
  lines(
    "'捨てるコメント",
    "'*開始局面のコメント1",
    "'*",
    "'",
    "'**開始局面のコメント2",
    "PI",
    "'*手番の前",
    "+",
    "'*手番の後",
    "+7776FU",
    "'*1手目のコメント",
    "'捨てる",
    "'*1手目のコメント2",
    "'*  ",
    "-3334FU",
    "%TORYO",
    "'*投了のコメント",
  ),
  // `,` で1行に並べた文。`'`・`N`・`$` で始まる行は区切らない。空の文、読めない文。
  lines("PI,+", "+7776FU,T1,-3334FU,T2", "+2726FU,%TORYO"),
  lines("N+a,b", "$SITE:x,y", "'*c,d", "PI,+", "+7776FU,", ",,-3334FU", "+2726FU,xyz,T5"),
  lines("PI82HI22KA,-", "-5142OU,T3,+7776FU"),
  // `/` の後の2局目。改行の揺れ、終わりの `/`、`/` でない行（前後の空白、1行目、2字）。
  lines(header, "+7776FU", "/", "V2.2", "PI", "+", "+2726FU"),
  [header, "+7776FU", "/", "PI", "-", "-3334FU", ""].join("\r\n"),
  // `/` の前の行の末尾に `\r` を残すと、コメントと名前が読めなくなる。
  ["PI", "+", "+7776FU", "'*最後のコメント", "/", "'*2局目"].join("\r\n"),
  ["N+名前", "/", "N+2局目"].join("\r\n"),
  lines(header, "+7776FU", "/"),
  lines(header, "+7776FU", "/", "/", "-3334FU"),
  lines(header, "+7776FU", "/ ", "-3334FU"),
  lines(header, "+7776FU", " /", "-3334FU"),
  lines(header, "+7776FU", "//", "-3334FU"),
  lines("/", header, "+7776FU"),
  lines(header, "+7776FU") + "\n/\r",
  // 終局の後ろの文。指し手はその終局の分岐になる。見出しと開始局面の文は読まない。
  lines(header, "+7776FU", "%TORYO", "-3334FU", "+2726FU", "%CHUDAN", "-8384FU"),
  lines(header, "+7776FU", "%CHUDAN", "-3334FU", "T5", "+2726FU", "%TORYO"),
  lines(header, "+7776FU", "%TORYO", "%CHUDAN", "-3334FU"),
  lines(header, "+7776FU", "$END_TIME:2022/05/05 15:00:00", "N+後の名前", "PI", "P1 *  *  *  *  *  *  *  *  * ", "P+00FU", "-", "V2", "-3334FU"),
  lines(header, "+7776FU", "%TORYO", "N+2局目", "PI", "+", "+7776FU"),
  // 指し手。成る手・取る手・打つ手・持っていない駒を打つ手・相手の駒を動かす手・同じ升への手。
  lines(header, "+7776FU", "-3334FU", "+8822UM", "-3122GI", "+0055KA", "-2255GI", "+0033KA", "-4132KI"),
  lines(header, "+2858HI", "-8252HI", "+5852RY", "-6152KI"),
  lines("PI", "-", "+7776FU"),
  lines(header, "-3334FU"),
  lines(header, "+7776FUxyz", "-3334FU,T1"),
  lines(header, "+5958OU", "-5152OU", "+5859OU", "-5251OU", "+5958OU", "-5152OU", "+5859OU", "-5251OU", "+5958OU", "-5152OU", "+5859OU", "-5251OU"),
  // 読めない入力。手番の行の前の指し手の節の文、駒の名前、手番、指せない手、駒の違い。
  lines("+7776FU", "PI", "+"),
  lines("PI", "T10", "+"),
  lines("V2.2", "%TORYO", "PI", "+"),
  lines(header, "-3334FU"),
  lines(header, "+7776XX"),
  lines(header, "+7776fu"),
  lines(header, "+5556FU"),
  lines(header, "+7776KY"),
  lines(header, "+7776TO"),
  lines(header, "+8822KA"),
  lines(header, "+0055FU"),
  lines(header, "+7776FU,-3334XX"),
  // 平手と駒落ちの `PI`。落とす駒の名前は見ない。`PI` の後の段と駒別の行。
  ...["PI82HI22KA", "PI22KA", "PI82HI", "PI11KY", "PI19KY", "PI82HI22KA91KY11KY", "PI82XX", "PI99FU", "PI82HI22KA91KY81KE21KE11KY"].map((pi) => lines(pi, "-", "-5142OU")),
  lines("PI82", "PI00FU", "PI82HI2", "PI82hi", "+"),
  lines("P+00FU", "PI", "+"),
  lines("PI", "P5 *  *  *  * +KA *  *  *  * ", "+"),
  // 一括の開始局面。詰まった空きの升（` * * `）、空きの升の後ろの空白、詰まった升の後ろの駒（字がずれる）。
  lines(...fullBoard, "+"),
  lines(...fullBoard.map((row) => row.replaceAll(" *  * ", " * * ")), "-"),
  lines(...fullBoard.map((row) => row.replaceAll(" * ", " *").replace(/ $/, "")), "+"),
  lines("P1 * * * * * * * * *", "P2 *+FU * * * * * * *", "+"),
  lines("P1 *  *  *  *  *  *  *  *  *", "+"),
  lines("P1-XX *  *  *  *  *  *  *  * ", "+"),
  lines("P1-OU *  *  *  *  *  *  * ", "P0 *  *  *  *  *  *  *  *  * ", "P1-ou *  *  *  *  *  *  *  * ", "+"),
  // 駒別の開始局面。持ち駒、残り全部（`00AL`）、玉と成った駒の持ち駒、読めない駒、升の字が空白か数字でない、
  // 4 字に満たない後ろ、`00AL` の後ろ。
  lines("P-11OU", "P+22KI", "P+00KI00FU00FU", "P-00AL", "+"),
  lines("P-51OU", "P+59OU", "P+00AL", "-"),
  lines("P+00AL", "P-00AL", "+"),
  lines("P-51OU", "P+00HI00HI00HI", "P-00AL", "+"),
  lines("P+00OU00TO00UM", "P-00RY", "+"),
  lines("P+00XX", "+"),
  lines("P+ 1FU 0KI", "P-\t1GI", "+"),
  lines("P+x1FU1xKI00KA", "+"),
  lines("P+00FUab", "P+00AL00FU", "+"),
  lines("P+", "P-", "P+5", "+"),
  lines("P+55TO", "P-55NG", "+"),
  lines("P+00ＦＵ", "+"),
  // 4 単位ずつ切ると、サロゲートペアの字が2つに分かれる（DIFF-024）。1つ目の区切りと2つ目の区切りで
  lines("P+00F𠮷", "+"),
  lines("P-00FU00K𠮷", "+"),
  // 読めない行と空白の行。改行の字を含む最後の行、`\r` だけで区切った入力、BOM。
  lines("知らない行", "  ", "　", "PI", "+", "+77", "P0", "xyz", "+7776FU"),
  "PI\r\n+\r\n+7776FU\r\n'*コメント\r",
  "PI\n+\n+7776FU\nN+名前\r",
  "PI\n+\n+7776FU\n%TORYO\r",
  "PI\n+\n+7776FU\nT5\r",
  "V2.2\rPI\r+\r+7776FU\r",
  "﻿V2.2\nPI\n+\n+7776FU",
  "PI\n+\n'*a b\n'*c",
];

// `parseCSAMove` は文の形を見ずに字の位置で読む。局面と文の組を並べる。
const csaMovePositions = [
  InitialPositionSFEN.STANDARD,
  "lnsgkgsnl/1r5b1/ppppppppp/9/9/2P6/PP1PPPPPP/1B5R1/LNSGKGSNL w - 2",
  InitialPositionSFEN.HANDICAP_2PIECES,
  "lnsgkgsnl/1r5+B1/pppppp1pp/6p2/9/2P6/PP1PPPPPP/7R1/LNSGKGSNL w B 4",
  "4k4/9/9/9/9/9/9/9/4K4 b RBGSNLP2r2b2g2s2n2l15p 1",
].map((sfen) => Position.newBySFEN(sfen));
const csaMoveLines = [
  "+7776FU",
  "-3334FU",
  "+2726FU",
  "-8384FU",
  "+8822UM",
  "+8822KA",
  "-2288UM",
  "+0055KA",
  "-0055KA",
  "+0055FU",
  "+0055XX",
  "+0000FU",
  "+5958OU",
  "-5152OU",
  "+5556FU",
  "+7776KY",
  "+7776TO",
  "+7776fu",
  "+7776FUxyz",
  "+7776F",
  "+7776",
  "+",
  "",
  " 7776FU",
  "x3334FU",
  "+7 76FU",
  "+ 776FU",
  "+  76FU",
  "+x776FU",
  "+７７７６FU",
  "+7776😀",
  "+0 55KA",
  "+ 055KA",
  "+77 6FU",
  "+770 FU",
  "-33 4FU",
  "+5900OU",
];

// 書き手。tsshogi は本譜を今の分岐の選択で決めるので、写して分岐の選択を最初に戻してから書く（Rust は最初の分岐を辿る）。
// DIFF-021: 開始日時・終了日時・対局日は、tsshogi が日付を落とし、終了日時の代わりに対局日を書く。正解から外すため、
// 写した棋譜から3つのキーを消して書く。Rust のテストも同じキーを消して書く。
const keysWrittenDifferently = [RecordMetadataKey.START_DATETIME, RecordMetadataKey.END_DATETIME, RecordMetadataKey.DATE];
function csaAt(record, options) {
  return entry(undefined, [record, ...(options === undefined ? [] : [options])], () => {
    const copied = recordOfTree(treeOf(record));
    copied.resetAllBranchSelection();
    for (const key of keysWrittenDifferently) {
      copied.metadata.setStandardMetadata(key, "");
    }
    return exportCSA(copied, options);
  });
}
const csaOptions = [
  { returnCode: "\r\n" },
  { v3: {} },
  { v3: { encoding: "SHIFT_JIS", milliseconds: true } },
  { v3: { encoding: "UTF-8", milliseconds: false } },
  { comment: "1行目\n2行目" },
  { comment: "", v3: { milliseconds: true }, returnCode: "\r\n" },
];
const exportCSACalls = [
  ...[...exportRecords, ...records, ...shapeRecords].map((record) => csaAt(record)),
  ...exportRecords.flatMap((record) => csaOptions.map((options) => csaAt(record, options))),
];

export default {
  formatCSAMove: [...moves, ...sampleMoves.map((move) => move.withPromote())].map((move) =>
    entry(undefined, [move], () => formatCSAMove(move)),
  ),
  exportCSA: exportCSACalls,
  getSpecialMoveByName: names.flatMap((name) =>
    colors.map((color) => entry(undefined, [name, color], () => getSpecialMoveByName(name, color))),
  ),
  getCSASpecialMoveName: specialMoves.flatMap((move) =>
    colors.map((color) => entry(undefined, [move, color], () => getCSASpecialMoveName(move, color))),
  ),
  parseCSAMove: csaMovePositions.flatMap((position) =>
    csaMoveLines.map((line) => entry(undefined, [position, line], () => parseCSAMove(position, line))),
  ),
  importCSA: fn([...csaInputs, ...shapeCsaInputs], importCSA),
};
