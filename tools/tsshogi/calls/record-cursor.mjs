// 棋譜の今の手を動かす操作と、今の手から引く値の呼び出し（#55）。正解は record.json に、record.mjs の呼び出しと並べて書く。
//
// 棋譜ごとに操作の列を決め、写した棋譜で全部の分岐点の選択を戻して開始局面から流す。操作1つを、その名前の呼び出し
// 1つとして書く。`this` は棋譜と、その前に流した操作の列（`steps`）、`after` は操作の後に今の手から引いた値。
// Rust のテストは同じ棋譜で `RecordCursor::new` から同じ列を流し、同じ値を引いて比べる。

import { Color, Move, PieceType, Position, Record, Square, SpecialMoveType, anySpecialMove } from "tsshogi";
import { encode, nodesOf, treeOf } from "./encode.mjs";
import { records, recordOfTree } from "./record.mjs";

// `steps` に書く印。`gotoNode` には別の棋譜の開始局面のノードを渡す。
const OTHER_RECORD_NODE = { otherRecord: true };
const otherRecord = new Record();

// 棋譜を写し、全部の分岐点で最初の分岐を選んだ開始局面にする（Rust の `RecordCursor::new` と同じ状態）。
export function freshCopy(record) {
  const copied = recordOfTree(treeOf(record));
  copied.resetAllBranchSelection();
  copied.goto(0);
  // DIFF-023: 確認で弾かれる手を組む途中で指して戻すと、開始局面に戻っても局面がずれたまま残る。Rust は開始局面から
  // 始めるので、ずれを消してから流す。流した後のずれは比べる。
  copied._position = copied.initialPosition.clone();
  return copied;
}

export function apply(record, nodes, [name, arg]) {
  switch (name) {
    case "goBack":
      return record.goBack();
    case "goForward":
      return record.goForward();
    case "goto":
      return record.goto(arg);
    case "gotoNode":
      return record.gotoNode(arg === OTHER_RECORD_NODE || arg?.otherRecord ? otherRecord.first : nodes[arg]);
    case "switchBranchByIndex":
      return record.switchBranchByIndex(arg);
    case "_switchBranchByIndex":
      return record._switchBranchByIndex(arg);
    case "resetAllBranchSelection":
      return record.resetAllBranchSelection();
    case "jumpToBookmark":
      return record.jumpToBookmark(arg);
    default:
      throw new Error(`知らない操作: ${name}`);
  }
}

// 操作の後に今の手から引く値。手順は長さと末端のノード、分岐の選択は最初の分岐と違うノードの添字だけを書く。
export function observe(record, nodes, indexOf) {
  const moves = record.moves;
  return {
    current: indexOf.get(record.current),
    sfen: record.sfen,
    moves: moves.length,
    movesLast: indexOf.get(moves.at(-1)),
    movesBefore: record.movesBefore.length,
    length: record.length,
    branchBegin: indexOf.get(record.branchBegin),
    activeBranch: nodes.flatMap((node, index) => (node.activeBranch !== node.isFirstBranch ? [index] : [])),
  };
}

// 今の状態の `record` で `jumpToBookmark(bookmark)` を呼ぶと返らなくなるなら真。`record` は変えない。
// tsshogi は今の手と合流するノードまで戻ってから、しおりまでの手を確認して指し、弾かれる手があると返らなくなる
// （DIFF-022）。戻った後の局面は、確認で弾かれる手を戻したずれを持ちうるので、今の局面から同じ順に戻して確かめる。
export function jumpWouldHang(record, bookmark) {
  if (record.current.bookmark === bookmark) {
    return false;
  }
  const target = record.find((node) => node.bookmark === bookmark);
  if (!target) {
    return false;
  }
  const route = [];
  for (let p = target; p; p = p.prev) {
    route[p.ply] = p;
  }
  const position = record.position.clone();
  let current = record.current;
  while (current !== route[current.ply]) {
    if (current.move instanceof Move) {
      position.undoMove(current.move);
    }
    current = current.prev;
  }
  for (const node of route.slice(current.ply + 1)) {
    if (node.move instanceof Move) {
      if (!position.isValidMove(node.move)) {
        return true;
      }
      position.doMove(node.move, { ignoreValidation: true });
    }
  }
  return false;
}

// 棋譜の形から操作の列を決める。無い手数・根での戻る・無い分岐・無いしおり・別の棋譜のノードを、どの棋譜でも流す。
function stepsFor(record) {
  const nodes = nodesOf(record);
  const indexOf = new Map(nodes.map((node, index) => [node, index]));
  const sideBranches = nodes.filter((node) => node.branchIndex > 0);
  const picked = [...new Set([sideBranches[0], sideBranches[Math.floor(sideBranches.length / 2)], sideBranches.at(-1)])].filter(
    Boolean,
  );
  const bookmarks = [...new Set(nodes.map((node) => node.bookmark).filter(Boolean))].filter(
    // 開始局面から見て弾かれる手の先のしおりは、操作の列に入れない。
    (bookmark) => !jumpWouldHang(record, bookmark),
  );
  const steps = [
    ["goForward"],
    ["goForward"],
    ["goBack"],
    ["goto", 1000],
    ["goForward"],
    ["goto", 0],
    ["goBack"],
    ["switchBranchByIndex", 0],
    ["switchBranchByIndex", 1],
  ];
  for (const node of picked) {
    steps.push(
      ["gotoNode", indexOf.get(node)],
      // 開始局面へ戻ってから同じ手数へ進むと、覚えている選択を辿る。
      ["goto", 0],
      ["goto", node.ply + 2],
      ["goto", node.ply],
      ["switchBranchByIndex", 0],
      ["switchBranchByIndex", node.branchIndex],
      ["_switchBranchByIndex", 99],
      ["goForward"],
      ["goBack"],
      ["goBack"],
    );
  }
  steps.push(["gotoNode", nodes.length - 1], ["gotoNode", OTHER_RECORD_NODE], ["resetAllBranchSelection"], ["goto", 1000]);
  for (const bookmark of bookmarks.slice(0, 3)) {
    steps.push(["jumpToBookmark", bookmark], ["jumpToBookmark", bookmark], ["goto", 0]);
  }
  steps.push(["jumpToBookmark", "無いしおり"], ["jumpToBookmark", ""], ["goto", 3], ["resetAllBranchSelection"]);
  return steps;
}

// 棋譜1つの操作の列を流し、操作ごとの呼び出しを名前ごとに集める。今の手から引く値は、操作ごとに `after` に縮めて
// 書き、そのままの値の呼び出しは開始局面と最後の状態でだけ書く。全部の状態で書くと、正解が 3MB 増える。
function run(record, calls) {
  const steps = stepsFor(freshCopy(record));
  const live = freshCopy(record);
  const nodes = nodesOf(live);
  const indexOf = new Map(nodes.map((node, index) => [node, index]));
  const self = (prefix) => ({ ...encode(record), steps: prefix });
  const push = (name, entry) => (calls[name] ??= []).push(entry);
  const writeGetters = (prefix) => {
    const index = (node) => indexOf.get(node);
    push("Record.current", { this: self(prefix), args: [], returns: index(live.current) });
    push("Record.position", { this: self(prefix), args: [], returns: encode(live.position) });
    push("Record.sfen", { this: self(prefix), args: [], returns: live.sfen });
    push("Record.moves", { this: self(prefix), args: [], returns: live.moves.map(index) });
    push("Record.movesBefore", { this: self(prefix), args: [], returns: live.movesBefore.map(index) });
    push("Record.length", { this: self(prefix), args: [], returns: live.length });
    push("Record.branchBegin", { this: self(prefix), args: [], returns: index(live.branchBegin) });
    push("Node.activeBranch", { this: self(prefix), args: [], returns: nodes.map((node) => node.activeBranch) });
  };
  writeGetters([]);
  steps.forEach((step, at) => {
    const prefix = steps.slice(0, at);
    // 局面がずれた後は、開始局面から見て通る手でも弾かれうる。返らなくなる前に落とす。
    if (step[0] === "jumpToBookmark" && jumpWouldHang(live, step[1])) {
      throw new Error(`jumpToBookmark が返らなくなる（DIFF-022）: ${JSON.stringify(self(prefix))} ${step[1]}`);
    }
    const result = apply(live, nodes, step);
    const outcome = result === undefined ? { undefined: true } : { returns: result };
    push(`Record.${step[0]}`, {
      this: self(prefix),
      args: step.length > 1 ? [step[1]] : [],
      ...outcome,
      after: observe(live, nodes, indexOf),
    });
  });
  writeGetters(steps);
}

// 入れ子の分岐・特殊な指し手の分岐・同じ名前のしおり・開始局面のしおりを持つ棋譜。
//
// 開始局面 ─ 7g7f ─ 3c3d ─ 2g2f ─ 8c8d ─ 2f2e
//          │      │      │      └ 4c4d（しおり「同じ」）─ 2f2e
//          │      │      └ 6g6f ─ 8c8d ─ 投了
//          │      │             │      └ 6f6e（しおり「深い」）
//          │      │             └ 中断
//          │      └ 8c8d ─ 2g2f
//          │             └ 6g6f（しおり「同じ」）
//          ├ 2g2f ─ 8c8d ─ 2f2e ─ 8d8e
//          └ 不戦勝
export function craftNestedRecord() {
  const record = new Record();
  record.first.bookmark = "根";
  const play = (usi) => record.append(record.position.createMoveByUSI(usi), { ignoreValidation: true });
  const at = (...usis) => {
    record.goto(0);
    record.resetAllBranchSelection();
    for (const usi of usis) {
      for (let p = record.current.next; p; p = p.branch) {
        if (p.move instanceof Move && p.move.usi === usi) {
          record.gotoNode(p);
          break;
        }
      }
    }
  };
  for (const usi of ["7g7f", "3c3d", "2g2f", "8c8d", "2f2e"]) play(usi);
  at("7g7f", "3c3d", "2g2f");
  play("4c4d");
  record.current.bookmark = "同じ";
  play("2f2e");
  at("7g7f", "3c3d");
  play("6g6f");
  play("8c8d");
  record.append(SpecialMoveType.RESIGN);
  at("7g7f", "3c3d", "6g6f");
  play("6f6e");
  record.current.bookmark = "深い";
  at("7g7f", "3c3d");
  record.append(SpecialMoveType.INTERRUPT);
  at("7g7f");
  play("8c8d");
  play("2g2f");
  at("7g7f", "8c8d");
  play("6g6f");
  record.current.bookmark = "同じ";
  record.goto(0);
  for (const usi of ["2g2f", "8c8d", "2f2e", "8d8e"]) play(usi);
  record.goto(0);
  record.append(anySpecialMove("不戦勝"));
  record.goto(0);
  return record;
}

// 確認で弾かれる手を記録した棋譜。確認せずに指して戻すと、局面が指す前と違うことがある。
// 1手目は持っていない飛を打ち、2手目は自分の駒を取る。分岐とその先のしおりも持つ。
export function craftInvalidMovesRecord() {
  const record = new Record();
  const force = (move) => record.append(move, { ignoreValidation: true });
  force(new Move(PieceType.ROOK, new Square(5, 5), false, Color.WHITE, PieceType.ROOK, null));
  force(new Move(new Square(2, 8), new Square(2, 7), false, Color.BLACK, PieceType.ROOK, PieceType.PAWN));
  record.current.bookmark = "反則の先";
  record.goto(1);
  force(record.position.createMoveByUSI("3c3d"));
  force(record.position.createMoveByUSI("2g2f"));
  record.current.bookmark = "分岐の先";
  record.goto(0);
  force(record.position.createMoveByUSI("2g2f"));
  record.goto(0);
  return record;
}

// 手の無い棋譜と、後手から指す開始局面で1本だけの棋譜。
export function craftShortRecords() {
  const handicap = new Record(Position.newBySFEN("lnsgkgsnl/1r7/ppppppppp/9/9/9/PPPPPPPPP/7R1/LNSGKGSNL w - 1"));
  handicap.append(handicap.position.createMoveByUSI("3c3d"));
  handicap.goto(0);
  return [new Record(), handicap];
}

const craftedForCursor = [craftNestedRecord(), craftInvalidMovesRecord(), ...craftShortRecords()];

const calls = {};
for (const record of [...craftedForCursor, ...records]) {
  run(record, calls);
}

export default calls;
