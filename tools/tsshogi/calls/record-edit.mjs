// 棋譜の編集の呼び出し（#6）。正解は record.json に、record.mjs・record-cursor.mjs の呼び出しと並べて書く。
//
// 棋譜ごとに、写した棋譜（全部の分岐点で最初の分岐を選んだ開始局面）へ、編集と今の手の操作を混ぜた列を流す。操作の
// 引数は流しながら今の棋譜から決める（例: 今の局面で指せる手のうち、次の手に無いもの）。編集の操作1つを、その名前の
// 呼び出し1つとして書く。`this` は棋譜と、その前に流した操作の列（`steps`）、`after` は操作の後に今の手から引いた値と、
// 棋譜の USI（`getUSI`）と JKF（`exportJKFString`）。Rust のテストは同じ棋譜で `RecordCursor::new` から同じ列を流し、
// 同じ値を引いて比べる。乱数で作った列は write-edit-golden.mjs が別のファイルに書く。

import { Color, Move, PieceType, Position, Record, SpecialMoveType, Square, exportJKFString, specialMove } from "tsshogi";
import { encode, nodesOf, treeOf } from "./encode.mjs";
import { recordOfTree } from "./record.mjs";
import {
  apply as applyCursorStep,
  craftInvalidMovesRecord,
  craftNestedRecord,
  craftShortRecords,
  freshCopy,
  observe,
} from "./record-cursor.mjs";
import { validMoves } from "./random.mjs";

// 編集の操作。tsshogi の Record の名前で、今の手に当てる。
export const editNames = ["append", "swapWithNextBranch", "swapWithPreviousBranch", "removeCurrentMove", "removeNextMove"];

// 操作1つを流し、tsshogi の戻り値を返す。編集と今の手の操作のほかに、今の手のしおり・コメント・消費時間を書く操作を持つ
// （tsshogi に名前の無い操作なので、正解の呼び出しにはしない）。
export function applyStep(record, step) {
  const [name, ...args] = step;
  switch (name) {
    case "append":
      return record.append(args[0], args[1]);
    case "swapWithNextBranch":
      return record.swapWithNextBranch();
    case "swapWithPreviousBranch":
      return record.swapWithPreviousBranch();
    case "removeCurrentMove":
      return record.removeCurrentMove();
    case "removeNextMove":
      return record.removeNextMove();
    case "setBookmark":
      record.current.bookmark = args[0];
      return undefined;
    case "setComment":
      record.current.comment = args[0];
      return undefined;
    case "setElapsedMs":
      record.current.setElapsedMs(args[0]);
      return undefined;
    default:
      return applyCursorStep(record, nodesOf(record), step);
  }
}

// 今のノードの王手と次の手番。足した手の王手は、今の局面で指したか開始局面から指し直したかで変わりうる。
export const currentFlags = (record) => ({ isCheck: record.current.isCheck, nextColor: record.current.nextColor });

// 操作の後に引く値。ノードの添字は、操作の後の棋譜の forEach の順。
export function observeEdit(record) {
  const nodes = nodesOf(record);
  const indexOf = new Map(nodes.map((node, index) => [node, index]));
  return { ...observe(record, nodes, indexOf), ...currentFlags(record), usi: record.usi, jkf: exportJKFString(record) };
}

export const outcomeOf = (result) => (result === undefined ? { undefined: true } : { returns: result });

const childrenOf = (record) => {
  const children = [];
  for (let p = record.current.next; p; p = p.branch) {
    children.push(p);
  }
  return children;
};

// 今の局面で指せる手のうち、次の手に無いもの。USI の順。
export function newMoves(record) {
  const existing = childrenOf(record).map((child) => child.move);
  return validMoves(record.position).filter((move) => !existing.some((other) => other.equals?.(move)));
}

// 相手の手番の局面で指せる手。今の局面では手番が違うので、確認すると指せない。
export function opponentMoves(record) {
  const sfen = record.position.sfen.replace(/ [bw] /, (turn) => (turn === " b " ? " w " : " b "));
  return validMoves(Position.newBySFEN(sfen));
}

// 操作の列の1つ。今の棋譜から操作を決め、決められなければ null（その操作を飛ばす）。
const step =
  (...fixed) =>
  () =>
    fixed;
const appendExisting = (k) => (record) => {
  const child = childrenOf(record)[k];
  return child ? ["append", child.move] : null;
};
const appendNew = (k) => (record) => {
  const move = newMoves(record)[k];
  return move ? ["append", move] : null;
};
const appendSpecial = (move) => () => ["append", move];
const appendInvalid = () => (record) => {
  const move = opponentMoves(record)[0];
  return move ? ["append", move] : null;
};
const appendInvalidForced = () => (record) => {
  const move = opponentMoves(record)[0];
  return move ? ["append", move, { ignoreValidation: true }] : null;
};
// 開始局面から指し直した局面で作った手。確認せずに指した手を指して戻した後は、今の局面が指し直した局面と違い、
// 今の局面では指せない（record-cursor.mjs の確認で弾かれる手の棋譜で、最初の分岐を進んで戻ると 2h の飛車が後手になる）
// か、王手かどうかが変わる（下の craftCheckDriftRecord）ことがある。
const appendReplayed = (usi) => (record) => {
  const move = record.initialPosition.createMoveByUSI(usi);
  return move ? ["append", move] : null;
};
const gotoSideBranch = (which) => (record) => {
  const sides = nodesOf(record).filter((node) => node.branchIndex > 0);
  const node = { first: sides[0], middle: sides[Math.floor(sides.length / 2)], last: sides.at(-1) }[which];
  return node ? ["gotoNode", nodesOf(record).indexOf(node)] : null;
};

// どの棋譜にも流す列。編集の関数ごとの分かれ道を通す:
// - append: 次の手にある手（最初の分岐・最初でない分岐）、末端に足す、新しい分岐、特殊な指し手の上で同じ特殊な指し手・
//   別の手（戻ってから足す）、開始局面に特殊な指し手、確認で弾かれる手（確認する・しない）、指し直した局面でだけ
//   指せる手。名前だけの特殊な指し手は使わない。JKF に書くと tsshogi と違う（DIFF-010）ので、JKF で比べられない
// - swapWithNextBranch・swapWithPreviousBranch: 開始局面、最初の分岐、最後の分岐、真ん中の分岐、本譜にするまで繰り返す
// - removeCurrentMove: 末端、最初の分岐（次の分岐が本譜になる）、最初でない分岐、特殊な指し手、開始局面（全部を消す）、
//   手の無い開始局面
// - removeNextMove: 末端、分岐のある手、開始局面
// 編集の後に今の手の操作を挟み、選択がノードと一緒に動くか（並べ替えの後に開始局面から進む）を見る。
const plan = [
  step("resetAllBranchSelection"),
  step("goto", 1000),
  step("goto", 0),
  appendReplayed("2h3h"),
  step("goto", 0),
  appendReplayed("5i4i"),
  step("goto", 0),
  step("swapWithPreviousBranch"),
  step("swapWithNextBranch"),
  step("removeNextMove"),
  appendExisting(0),
  step("swapWithPreviousBranch"),
  step("swapWithNextBranch"),
  step("goto", 0),
  step("goto", 1000),
  step("goto", 1000),
  step("swapWithPreviousBranch"),
  step("goto", 1000),
  appendNew(0),
  appendSpecial(specialMove(SpecialMoveType.RESIGN)),
  appendSpecial(specialMove(SpecialMoveType.RESIGN)),
  appendSpecial(specialMove(SpecialMoveType.INTERRUPT)),
  appendNew(0),
  appendInvalid(),
  step("removeNextMove"),
  step("goto", 1),
  appendNew(0),
  step("goBack"),
  appendNew(1),
  step("swapWithPreviousBranch"),
  step("swapWithPreviousBranch"),
  step("swapWithPreviousBranch"),
  step("swapWithNextBranch"),
  step("goto", 0),
  step("goto", 1000),
  step("removeCurrentMove"),
  step("goto", 1),
  appendExisting(1),
  step("removeCurrentMove"),
  step("goForward"),
  step("swapWithNextBranch"),
  step("removeCurrentMove"),
  gotoSideBranch("first"),
  step("swapWithNextBranch"),
  step("goto", 0),
  step("goto", 1000),
  gotoSideBranch("middle"),
  step("swapWithPreviousBranch"),
  step("swapWithNextBranch"),
  step("removeNextMove"),
  gotoSideBranch("last"),
  step("removeCurrentMove"),
  step("resetAllBranchSelection"),
  step("goto", 2),
  step("removeNextMove"),
  step("goto", 0),
  appendSpecial(specialMove(SpecialMoveType.REPETITION_DRAW)),
  step("goBack"),
  step("removeCurrentMove"),
  step("removeCurrentMove"),
  step("removeNextMove"),
  appendNew(0),
  appendNew(0),
  appendInvalidForced(),
  appendNew(0),
];

// 棋譜1つに列を流し、編集の操作ごとの呼び出しを名前ごとに集める。
function run(record, calls) {
  const live = freshCopy(record);
  const steps = [];
  for (const decide of plan) {
    const next = decide(live);
    if (next === null) {
      continue;
    }
    const self = { ...encode(record), steps: encode(steps) };
    const result = applyStep(live, next);
    if (editNames.includes(next[0])) {
      (calls[`Record.${next[0]}`] ??= []).push({
        this: self,
        args: encode(next.slice(1)),
        ...outcomeOf(result),
        after: observeEdit(live),
      });
    }
    steps.push(next);
  }
}

// record-cursor.mjs の入れ子の棋譜は、開始局面の分岐に名前だけの特殊な指し手「不戦勝」を持つ。JKF に書くと tsshogi と
// 違う（DIFF-010）ので、決まった種類の不戦勝に替えた写しを使う。tsshogi も Rust も、決まった種類の不戦勝は書かない。
function withoutNamedSpecialMoves(record) {
  const tree = treeOf(record);
  const nodes = tree.nodes.map((node) =>
    node.move.type === "any" ? { ...node, move: specialMove(SpecialMoveType.WIN_BY_DEFAULT) } : node,
  );
  return recordOfTree({ ...tree, nodes });
}

// 先手の飛車が自分の金を取る手を確認せずに指した棋譜。指して戻すと 5b の金が後手の金になり、そこで先手が指した手は、
// 開始局面から指し直すと王手（5b の先手の金が 5a の玉に利く）なのに、今の局面では王手でない。
function craftCheckDriftRecord() {
  const record = new Record(Position.newBySFEN("4k4/4G4/9/9/4R4/9/9/9/4K4 b - 1"));
  record.append(new Move(new Square(5, 5), new Square(5, 2), false, Color.BLACK, PieceType.ROOK, PieceType.GOLD), {
    ignoreValidation: true,
  });
  record.goto(0);
  return record;
}

const calls = {};
const records = [
  withoutNamedSpecialMoves(craftNestedRecord()),
  craftInvalidMovesRecord(),
  ...craftShortRecords(),
  craftCheckDriftRecord(),
];
for (const record of records) {
  run(record, calls);
}

export default calls;
