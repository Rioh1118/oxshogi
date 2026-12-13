// 棋譜の USEN の読み書きの呼び出し。正解は record-usen.json に書く（record.json を大きくしない）。
//
// `Record.usen` は、今の手の呼び出しと同じく `this` に棋譜と操作の列（`steps`）を書き、Rust は `RecordCursor::new` から
// 同じ列を流してから書く。今の手は、開始局面と、全部の手順の欄の最初と最後のノードに置く。
// `newByUSEN` は、`usen` が書いた全部の文字列を、書いたときの欄の番号と今の手の手数などで読み、作った文字列と、それらを
// 種を固定した乱数で崩した文字列も読む。読んだ棋譜は、手の木と、今の手から引いた値を書く（下の `observeRead`）。

import { Move, Record, Square, InitialPositionSFEN } from "tsshogi";
import { encode, nodesOf } from "./encode.mjs";
import { records } from "./record.mjs";
import { apply, craftInvalidMovesRecord, craftNestedRecord, craftShortRecords, freshCopy, observe } from "./record-cursor.mjs";
import { breakString, createRandom, randomSettings } from "./random.mjs";

// 棋譜ごとの今の手。開始局面と、手順の欄（`usen` が切る所）ごとの最初と最後のノード。添字は forEach の順。
function currentNodesOf(record) {
  const nodes = nodesOf(record);
  const picked = new Set([0]);
  nodes.forEach((node, index) => {
    if (index === 0) {
      return;
    }
    const previous = nodes[index - 1];
    if (previous.ply + 1 !== node.ply) {
      picked.add(index - 1);
      picked.add(index);
    }
  });
  picked.add(nodes.length - 1);
  return [...picked].sort((a, b) => a - b);
}

// DIFF-025: tsshogi の `usen` は、欄を替えても前の欄の終わりの字を持ち越し、特殊な指し手の次の兄弟を同じ欄の続きに書く。
// oxshogi は欄ごとに終わりの字を書き、特殊な指し手の後ろの兄弟を新しい欄にする。その書き方の文字列を tsshogi で読んだ
// 結果も正解に入れ、oxshogi の書いた USEN を tsshogi が元の木に読むことを見る。
const usenHandTable = { pawn: 91, lance: 92, knight: 93, silver: 94, gold: 90, bishop: 95, rook: 96, king: 89, promPawn: 83, promLance: 84, promKnight: 85, promSilver: 86, horse: 87, dragon: 88 };
function oxshogiUsen(record) {
  const sfen = record.initialPosition.sfen;
  let usen = sfen === InitialPositionSFEN.STANDARD ? "" : sfen.replace(/ 1$/, "").replace(/\//g, "_").replace(/ /g, ".").replace(/\+/g, "z");
  let moves = "0.";
  let endMark = "";
  let lastPly = 0;
  record.forEach((node) => {
    if (node.ply === 0) {
      return;
    }
    if (lastPly + 1 !== node.ply) {
      usen += `~${moves}.${endMark}`;
      moves = `${node.ply - 1}.`;
      endMark = "";
    }
    lastPly = node.ply;
    const move = node.move;
    if (!(move instanceof Move)) {
      endMark = { resign: "r", timeout: "t", maxMoves: "j", impass: "j", draw: "j" }[move.type] ?? "p";
      return;
    }
    const from = move.from instanceof Square ? (move.from.rank - 1) * 9 + (move.from.file - 1) : usenHandTable[move.from];
    const to = (move.to.rank - 1) * 9 + (move.to.file - 1);
    moves += ((from * 81 + to) * 2 + (move.promote ? 1 : 0)).toString(36).padStart(3, "0");
  });
  return `${usen}~${moves}.${endMark}`;
}

const written = [];
const usenCalls = [];
// `newByUSEN` に渡す [文字列, 欄の番号, 手数]。
const reads = [];
const crafted = [craftNestedRecord(), craftInvalidMovesRecord(), ...craftShortRecords()];
for (const record of [...crafted, ...records]) {
  for (const index of currentNodesOf(record)) {
    const live = freshCopy(record);
    const steps = index === 0 ? [] : [["gotoNode", index]];
    for (const step of steps) {
      apply(live, nodesOf(live), step);
    }
    const [usen, branchIndex] = live.usen;
    usenCalls.push({ this: { ...encode(record), steps }, args: [], returns: [usen, branchIndex] });
    written.push(usen);
    const ply = live.current.ply;
    // 書いたときの今の手、同じ欄の1つ先と1つ前の手数、次の欄の同じ手数。
    reads.push([usen, branchIndex, ply], [usen, branchIndex, ply + 1], [usen, branchIndex + 1, ply]);
    if (ply > 0) {
      reads.push([usen, branchIndex, ply - 1]);
    }
  }
  const fixed = oxshogiUsen(record);
  if (fixed !== record.usen[0]) {
    reads.push([fixed, 0, 0], [fixed, 1, 2]);
  }
}

// 作った文字列。欄の数・開始局面の欄の崩れ・手数の欄の数でない字と符号と 16 進と大きな数・`.` の無い欄・余った部分・
// 終わりの字の全部と知らない字・3字に足りない指し手・base36 で読めない字・負の数・持ち駒の表の外の番号・移動元に駒の無い手・
// 相手の駒を動かす手・持ち駒を打つ手・成る手・同じ手の欄・UTF-16 の2単位の字。
const handicap = InitialPositionSFEN.HANDICAP_ROOK.replace(/ 1$/, "").replace(/\//g, "_").replace(/ /g, ".");
const craftedUsens = [
  "",
  "~",
  "~0",
  "~0.",
  "~0..",
  "~.7ku.",
  "~a.7ku.",
  "~1a.7ku.",
  "~ 1.7ku.",
  "~-1.7ku.",
  "~+0.7ku.",
  "~0x1.7ku.",
  "~0x.7ku.",
  "~99999999999999999999999.7ku.",
  "~0.7ku.~0",
  "~0.7ku.~1",
  "~0.7ku.~.2jm.",
  "~0.7ku.r",
  "~0.7ku.t",
  "~0.7ku.j",
  "~0.7ku.p",
  "~0.7ku.x",
  "~0.7ku.R",
  "~0.7ku.rr",
  "~0.7ku.r.",
  "~0.7ku.r.extra",
  "~0.7ku.r~0.7ku.t",
  "~0.7ku.r~1..t",
  "~0.7ku2jm.r~1.36e.",
  "~0.7ku2jm.~0.7ku36e.~1.36e6y2.",
  "~0.7k",
  "~0.7k.",
  "~0.7ku2.",
  "~0.!!!.",
  "~0.7k!.",
  "~0. 7k.",
  "~0.-7k.",
  "~0.+7k.",
  "~0.-00.",
  "~0.zzz.",
  "~0.2c0.",
  "~0.000.",
  "~0.5kx.",
  "~0.7ku3e4.",
  "~0.7ku3e4.~1.000.",
  "~0.7ku2jm6y2.~3.000.",
  "~0.7ku.~0.7ku.",
  "~0.7ku.~5.2jm.",
  "~0.7ku.~1.2jm.~1.2jm.",
  "~0.7KU.",
  "~0.7ku　.",
  "~0.7k\u{20bb7}.",
  "~\u{20bb7}0.7ku.",
  // サロゲートペアが3つずつの切れ目をずらす。tsshogi は UTF-16 の単位で切り、数の後ろを捨てて読める手にする。
  "~0.7ku2\u{1f600}.",
  "~0.7ku2\u{1f600}2jm.",
  "~0.2\u{1f600}7ku.",
  "~0.7ku.\u{1f600}",
  "~0.7ku2jm.~1\u{1f600}.36e.",
  "x~0.7ku.",
  `${handicap}~0.`,
  `${handicap}~0.2jm.`,
  `${handicap}.b.-~0.2jm.`,
  `${handicap}.w.-~0.2jm.`,
  `${handicap}.w.-.5~0.2jm.`,
  "9_9_9_9_9_9_9_9_9.b.P~0.4q8.",
  "9_9_9_9_9_9_9_9_9.b.P~0.4q9.",
  "9_9_9_9_9_9_9_9_9.b.-~0.4q8.",
  "4k4_9_9_9_9_9_9_9_4K4.b.Gr~0.4m8.~0.4pp.",
  "lnsgkgsnl_1r5b1_ppppppppp_9_9_9_PPPPPPPPP_1B5R1_LNSGKGSNL.b.-~0.7ku.",
  "zzz~0.",
];

// 崩した文字列の件数。種は段1の入力（random.mjs）と同じ。
export const randomInputs = { seed: randomSettings.seed, brokenUSENs: 400 };
const random = createRandom(randomSettings.seed);
const distinctWritten = [...new Set(written)];
const brokenUSENs = Array.from({ length: randomInputs.brokenUSENs }, () => {
  const source = random.pick([...distinctWritten, ...craftedUsens]);
  return breakString(random, source);
});
for (const usen of [...craftedUsens, ...brokenUSENs]) {
  reads.push([usen, 0, 0], [usen, random.below(3), 1 + random.below(6)]);
}

// 読んだ棋譜を縮めた値。手の木（開始局面と、ノードごとの親の添字と手。見出しとコメントなどは USEN に無いので書かない）と、
// 今の手から引いた値。木は欄の番号と手数に依らないので、欄の番号と手数が 0 の読みにだけ書く（どの文字列もその読みを持つ）。
function observeRead(read, withTree) {
  if (read instanceof Error) {
    return read;
  }
  const nodes = nodesOf(read);
  const indexOf = new Map(nodes.map((node, index) => [node, index]));
  const observed = { cursor: observe(read, nodes, indexOf) };
  if (withTree) {
    observed.tree = {
      initialPosition: read.initialPosition.sfen,
      nodes: nodes.slice(1).map((node) => [indexOf.get(node.prev), encode(node.move)]),
    };
  }
  return observed;
}

// 正解に入れない読み。どちらも、tsshogi の `append` を差し替えて見つけ、投げて止める。
// - DIFF-027: 移動元の番号が升にも持ち駒の表にも当たらない手（base36 で読めない字を含む）から、tsshogi は駒の種類が
//   `undefined` の手を作って足すか、足すときの表記で TypeError を投げる。Rust の型で表せず、Rust はエラーを返す
// - DIFF-028: 読んだ後に今の手へ進む手順に、確認で弾かれる手があると tsshogi は返らなくなる。そのときの `append` は偽を
//   返し続ける。読む途中の `append` は、確認せずに指すか特殊な指し手を足すので、偽を返さない
class Excluded extends Error {
  constructor(reason) {
    super(reason);
    this.reason = reason;
  }
}
const originalAppend = Record.prototype.append;
function readExcludingDifferences(usen, branchIndex, ply) {
  Record.prototype.append = function (move, ...rest) {
    if (move instanceof Move && (move.from === undefined || move.pieceType === undefined)) {
      throw new Excluded("unrepresentable");
    }
    const appended = originalAppend.call(this, move, ...rest);
    if (!appended) {
      throw new Excluded("hangs");
    }
    return appended;
  };
  try {
    return { result: Record.newByUSEN(usen, branchIndex, ply) };
  } catch (error) {
    if (error instanceof Excluded) {
      return { excluded: error.reason };
    }
    // DIFF-026: `.` の無い欄で tsshogi は TypeError を投げる。Rust はエラーを返す。
    return { throws: { name: error.name, message: error.message } };
  } finally {
    Record.prototype.append = originalAppend;
  }
}

const seenReads = new Set();
const newByUSENCalls = [];
const excluded = { unrepresentable: 0, hangs: 0 };
for (const [usen, branchIndex, ply] of reads) {
  const key = JSON.stringify([usen, branchIndex, ply]);
  if (seenReads.has(key)) {
    continue;
  }
  seenReads.add(key);
  const outcome = readExcludingDifferences(usen, branchIndex, ply);
  if (outcome.excluded) {
    excluded[outcome.excluded]++;
    continue;
  }
  const args = [encode(usen), branchIndex, ply];
  newByUSENCalls.push(outcome.throws ? { args, throws: outcome.throws } : { args, returns: encode(observeRead(outcome.result, branchIndex === 0 && ply === 0)) });
}
if (excluded.unrepresentable === 0 || excluded.hangs === 0) {
  throw new Error(`外した読みが足りない（${JSON.stringify(excluded)}）。作った入力を見直す`);
}

export default {
  "Record.usen": usenCalls,
  "static Record.newByUSEN": newByUSENCalls,
};
