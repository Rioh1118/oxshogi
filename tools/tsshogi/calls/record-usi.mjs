// 棋譜の USI の読み書きの呼び出し（#10）。正解は record.json に、record.mjs・record-cursor.mjs の呼び出しと並べて書く。
//
// `getUSI`・`usi` は、今の手の呼び出しと同じく `this` に棋譜と操作の列（`steps`）を書き、Rust は `RecordCursor::new` から
// 同じ列を流してから書く。`newByUSI` は、`getUSI` が書いた全部の文字列と、作った文字列と、それらを種を固定した乱数で
// 崩した文字列を読む。読んだ棋譜は木を書かず、全部の手を書いた USI と、今の局面の SFEN と手数を書く（下の `observeRead`）。

import { Record, getNextColorFromUSI, InitialPositionSFEN } from "tsshogi";
import { encode, nodesOf } from "./encode.mjs";
import { records } from "./record.mjs";
import { apply, craftInvalidMovesRecord, craftNestedRecord, craftShortRecords, freshCopy } from "./record-cursor.mjs";
import { breakString, createRandom, randomSettings } from "./random.mjs";

// 特殊な指し手の語を全部書き、今の手の先も書く指定。
const everything = { resign: true, repDraw: true, draw: true, timeout: true, break: true, win: true, allMoves: true };
// 開始局面の状態では、手を書かない指定だけを試す。ほかの状態では全部を試す。
const optionsAtStart = [undefined, { startpos: false }];
const optionsElsewhere = [undefined, { startpos: false }, { allMoves: true }, everything, { ...everything, startpos: false, allMoves: false }];

// 棋譜ごとの状態。開始局面、本譜の末端、最後の分岐（入れ子の深い所）、最後の分岐を選んだまま開始局面へ戻った所。
function statesOf(record) {
  const nodes = nodesOf(record);
  const lastSideBranch = nodes.findLastIndex((node) => node.branchIndex > 0);
  const states = [[], [["goto", 1000]]];
  if (lastSideBranch >= 0) {
    states.push([["gotoNode", lastSideBranch]], [["gotoNode", lastSideBranch], ["goto", 0]]);
  }
  return states;
}

const written = [];
const getUSICalls = [];
const usiCalls = [];
for (const record of [craftNestedRecord(), craftInvalidMovesRecord(), ...craftShortRecords(), ...records]) {
  for (const steps of statesOf(record)) {
    const live = freshCopy(record);
    const nodes = nodesOf(live);
    for (const step of steps) {
      apply(live, nodes, step);
    }
    const self = { ...encode(record), steps };
    usiCalls.push({ this: self, args: [], returns: live.usi });
    for (const options of steps.length === 0 ? optionsAtStart : optionsElsewhere) {
      const usi = live.getUSI(options);
      written.push(usi);
      getUSICalls.push({ this: self, args: options === undefined ? [] : [options], returns: usi });
    }
  }
}

// 読んだ棋譜を縮めた値。全部の手と特殊な指し手の語を書いた USI、今の局面の SFEN と今の手の手数（tsshogi は最後の手にいる）。
// 木の手は、USI の文字列と開始局面から決まる（移動元の駒を動かす）ので、木は書かない。
function observeRead(read) {
  if (read instanceof Error) {
    return read;
  }
  return { usi: read.getUSI(everything), sfen: read.sfen, ply: read.current.ply };
}

const handicap = InitialPositionSFEN.HANDICAP_ROOK;
const empty = "9/9/9/9/9/9/9/9/9 b - 1";
// 作った文字列。前置きの全部と崩したもの、SFEN の手数の有り無し、欄の区切りの崩れ、特殊な指し手の語の全部と後ろの手、
// 移動元に駒の無い手、持っていない駒を打つ手、成れない駒を成る手、相手の駒を動かす手、前後の空白と改行。
const craftedUSIs = [
  "",
  "startpos",
  "position startpos",
  "position startpos ",
  "position startpos moves",
  "position startpos moves ",
  "startpos moves 7g7f",
  "moves",
  "moves 7g7f 3c3d",
  "moves 7g7f 3c3d ",
  "Position startpos",
  " position startpos",
  "position  startpos moves 7g7f",
  "position startpos 7g7f",
  "position startpos  moves 7g7f",
  "position startpos moves  7g7f",
  "position startpos moves 7g7f  3c3d",
  "position startpos moves 7g7f\t3c3d",
  "position startpos moves 7g7f\n",
  "position startpos moves 7g7f\n3c3d",
  "position startpos moves 7g7f x 3c3d",
  "position startpos moves 7g7f 3c3d 8h2b+ 3a2b B*4e",
  "position startpos moves 7g7f 3c3d 8h2b 3a2b",
  "position startpos moves 5e5d",
  "position startpos moves 7g7f 7g7f",
  "position startpos moves P*5e",
  "position startpos moves K*5e G*5e",
  "position startpos moves 7g7f+",
  "position startpos moves 5i5h+",
  "position startpos moves 3c3d",
  "position startpos moves 1a1b 9i9h",
  "position startpos moves 7g7fxyz 3c3d+++",
  "position startpos moves 0a1a",
  "position startpos moves 7g7f resign",
  "position startpos moves 7g7f resign 3c3d",
  "position startpos moves rep_draw",
  "position startpos moves 7g7f draw 3c3d",
  "position startpos moves 7g7f 3c3d timeout",
  "position startpos moves break 7g7f",
  "position startpos moves 7g7f win",
  "position startpos moves 7g7f Resign",
  "position startpos moves 7g7f resign ",
  `position sfen ${InitialPositionSFEN.STANDARD}`,
  `position sfen ${InitialPositionSFEN.STANDARD} moves 7g7f`,
  `sfen ${handicap}`,
  `sfen ${handicap} moves 3c3d 7g7f`,
  `position sfen ${handicap.replace(/ 1$/, "")}`,
  `position sfen ${handicap.replace(/ 1$/, "")} moves 3c3d`,
  `position sfen ${handicap.replace(/ 1$/, " 99")} moves 3c3d`,
  `position sfen ${handicap.replace(/ 1$/, " abc")} moves`,
  `position sfen ${handicap} 3c3d`,
  `position sfen sfen ${handicap} moves 3c3d`,
  `position sfen ${empty} moves 5e5d`,
  `position sfen ${empty.replace("b - 1", "b P 1")} moves P*5e P*5d`,
  "position sfen",
  "position sfen ",
  "position sfen a",
  "position sfen a b",
  "position sfen a b c",
  "position sfen 9/9/9/9/9/9/9/9/9 x - 1",
  "position sfen 9/9/9/9/9/9/9/9/9 b",
  "sfen 9/9/9/9/9/9/9/9/9 b - 1 moves 5e5d",
];

// 崩した文字列の件数。種は段1の入力（random.mjs）と同じ。
export const randomInputs = { seed: randomSettings.seed, brokenUSIs: 600 };
const random = createRandom(randomSettings.seed);
// USI の語。崩すときに欄を替える。
const words = ["resign", "rep_draw", "draw", "timeout", "break", "win", "moves", "startpos", "sfen", "position", "", "7g7f", "G*5e", "+"];
const replaceSection = (text) => {
  const sections = text.split(" ");
  sections[random.below(sections.length)] = random.pick(words);
  return sections.join(" ");
};
// 指し手の列だけを崩す。前置きを崩すと、ほとんどが前置きで読めなくなる。
const breakMoves = (text) => {
  const at = text.indexOf(" moves ");
  return at < 0 ? breakString(random, text) : text.slice(0, at) + breakString(random, text.slice(at));
};
const distinctWritten = [...new Set(written)];
const brokenUSIs = Array.from({ length: randomInputs.brokenUSIs }, () => {
  const source = random.pick([...distinctWritten, ...craftedUSIs]);
  const breaks = [(text) => breakString(random, text), breakMoves, breakMoves, replaceSection];
  return breaks[random.below(breaks.length)](source);
});

const readInputs = [...new Set([...distinctWritten, ...craftedUSIs, ...brokenUSIs])];

export default {
  "Record.usi": usiCalls,
  "Record.getUSI": getUSICalls,
  "static Record.newByUSI": readInputs.map((input) => ({ args: [encode(input)], returns: encode(observeRead(Record.newByUSI(input))) })),
  getNextColorFromUSI: [
    ...new Set([
      ...readInputs,
      "  position startpos moves 7g7f\n",
      `position sfen ${handicap}`,
      `position sfen ${handicap} moves 3c3d`,
      "position sfen a b w c",
      "position sfen a b w c d moves e f",
      "x",
    ]),
  ].map((input) => ({ args: [encode(input)], returns: getNextColorFromUSI(input) })),
};
