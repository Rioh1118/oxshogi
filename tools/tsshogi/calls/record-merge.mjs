// 棋譜の合流と切り出しの呼び出し。正解は record-merge.json に書く（record.json を大きくしない）。
//
// `merge`・`mergeIntoCurrentPosition` は、今の手の呼び出しと同じく `this` に受ける側の棋譜と操作の列（`steps`）を書き、
// 引数に合流させる棋譜を書く。`after` は、呼んだ後に今の手から引いた値と、受ける側の木。`getSubtree` は、`this` の今の手から
// 切り出した棋譜の木と、その棋譜の今の手から引いた値を返す。Rust のテストは `RecordCursor::new` から同じ列を流して比べる。

import { Position, Record, InitialPositionSFEN } from "tsshogi";
import { encode, nodesOf, treeOf } from "./encode.mjs";
import { records } from "./record.mjs";
import { apply, craftInvalidMovesRecord, craftNestedRecord, craftShortRecords, freshCopy, observe } from "./record-cursor.mjs";

const play = (record, usi, option = { ignoreValidation: true }) =>
  record.append(record.position.createMoveByUSI(usi), option);

// 開始局面からの手順へ進む。手順の手は次の手の中から USI で選ぶ。
function goAlong(record, usis) {
  record.goto(0);
  for (const usi of usis) {
    for (let p = record.current.next; p; p = p.branch) {
      if (p.move.usi === usi) {
        record.gotoNode(p);
        break;
      }
    }
  }
}

// craftNestedRecord と手順の一部が重なり、ない分岐（５六歩、６八銀）と、重なる手の先の新しい手を持つ棋譜。
// 合流させる側の値が入ったノードと、空のノードを混ぜる。
function craftOverlappingRecord() {
  const record = new Record();
  for (const usi of ["7g7f", "3c3d", "6g6f", "8c8d", "6f6e", "4a3b"]) {
    play(record, usi);
  }
  goAlong(record, ["7g7f"]);
  play(record, "5c5d");
  play(record, "7i6h");
  goAlong(record, ["7g7f", "3c3d", "6g6f"]);
  play(record, "5c5d");
  record.goto(0);
  return record;
}

// コメント・消費時間・しおり・利用者のデータを、両方の棋譜の同じ手に、片方だけ・両方・JS で偽になる値で入れる。
// 受ける側（`keeping`）の値が空か偽なら、合流させる側（`incoming`）の値で埋まる。
const sharedLine = ["2g2f", "8c8d", "2f2e", "8d8e"];
function craftMetadataRecords() {
  const keeping = new Record();
  const incoming = new Record();
  for (const usi of sharedLine) {
    play(keeping, usi);
    play(incoming, usi);
  }
  const at = (record, ply) => {
    record.goto(ply);
    return record.current;
  };
  // 1手目: 受ける側は全部空、合流させる側は全部ある。
  at(incoming, 1).comment = "来た側のコメント\n";
  at(incoming, 1).bookmark = "来た側のしおり";
  at(incoming, 1).setElapsedMs(1500);
  at(incoming, 1).customData = { from: "incoming" };
  // 2手目: 両方にある。受ける側が残る。
  at(keeping, 2).comment = "受ける側のコメント\n";
  at(keeping, 2).bookmark = "受ける側のしおり";
  at(keeping, 2).setElapsedMs(2000);
  at(keeping, 2).customData = ["keeping"];
  at(incoming, 2).comment = "来た側の2手目\n";
  at(incoming, 2).bookmark = "来た側の2手目";
  at(incoming, 2).setElapsedMs(3000);
  at(incoming, 2).customData = "incoming";
  // 3手目: 受ける側の利用者のデータは JS で偽になる値。合流させる側の値で埋まる。
  at(keeping, 3).customData = 0;
  at(incoming, 3).customData = true;
  at(incoming, 3).setElapsedMs(500);
  // 4手目: 合流させる側の値が偽（空の文字列、0、false）。埋めない。
  at(keeping, 4).customData = "";
  at(incoming, 4).customData = false;
  at(incoming, 4).comment = "";
  // 合流させる側にだけある分岐の手にも値を入れる。
  at(incoming, 2);
  play(incoming, "7g7f");
  incoming.current.comment = "新しい分岐\n";
  incoming.current.setElapsedMs(700);
  // 開始局面のノードの値は合流しない。
  incoming.first.comment = "開始局面のコメント\n";
  keeping.goto(0);
  incoming.goto(0);
  return { keeping, incoming };
}

// 後手から指す駒落ちの棋譜。平手の棋譜へ合流させると、開始局面の違いで `merge` は偽、`mergeIntoCurrentPosition` は
// 指せない手を飛ばす。
function craftHandicapRecord() {
  const record = new Record(Position.newBySFEN(InitialPositionSFEN.HANDICAP_ROOK));
  for (const usi of ["3c3d", "7g7f", "8c8d"]) {
    play(record, usi);
  }
  record.goto(1);
  play(record, "2g2f");
  record.goto(0);
  return record;
}

const nested = craftNestedRecord();
const invalidMoves = craftInvalidMovesRecord();
const [empty, shortHandicap] = craftShortRecords();
const overlapping = craftOverlappingRecord();
const handicap = craftHandicapRecord();
const { keeping, incoming } = craftMetadataRecords();
// 題材の棋譜から、分岐を持つ平手の棋譜を1つ。木が大きくならないよう、ノードの少ないものを選ぶ。
const subject = records
  .filter((record) => encode(record).record !== undefined)
  .filter((record) => record.initialPosition.sfen === InitialPositionSFEN.STANDARD)
  .filter((record) => nodesOf(record).some((node) => node.branchIndex > 0))
  .sort((a, b) => nodesOf(a).length - nodesOf(b).length)[0];

// 受ける側の棋譜と、合流させる棋譜の組。
// - 開始局面が同じ: 入れ子と重なる棋譜、自分自身、空の棋譜、題材
// - 開始局面が違う: 駒落ち、後手から指す1本
// - 指せない手がある: 確認で弾かれる手を記録した棋譜（受ける側・合流させる側の両方）
// - コメント・消費時間・しおり・利用者のデータが両方にある
const pairs = [
  [nested, overlapping],
  [overlapping, nested],
  [nested, nested],
  [nested, empty],
  [empty, nested],
  [nested, handicap],
  [handicap, shortHandicap],
  [nested, invalidMoves],
  [invalidMoves, nested],
  [invalidMoves, invalidMoves],
  [keeping, incoming],
  [incoming, keeping],
  [subject, overlapping],
  [overlapping, subject],
];

// 受ける側の今の手。開始局面、２手目、本譜の末端、最後の分岐のノード。添字は forEach の順。
function stepsOf(record) {
  const nodes = nodesOf(record);
  const sides = nodes.flatMap((node, index) => (node.branchIndex > 0 ? [index] : []));
  return [[], [["goto", 2]], [["goto", 1000]], ...(sides.length ? [[["gotoNode", sides.at(-1)]]] : [])];
}

function prepare(record, steps) {
  const live = freshCopy(record);
  for (const step of steps) {
    apply(live, nodesOf(live), step);
  }
  return live;
}

const observeAll = (record) => {
  const nodes = nodesOf(record);
  const indexOf = new Map(nodes.map((node, index) => [node, index]));
  return { ...observe(record, nodes, indexOf), tree: treeOf(record) };
};

const mergeCalls = [];
const mergeIntoCalls = [];
for (const [receiving, merged] of pairs) {
  for (const steps of stepsOf(receiving)) {
    const self = { ...encode(receiving), steps: encode(steps) };
    const live = prepare(receiving, steps);
    mergeCalls.push({ this: self, args: [encode(merged)], returns: live.merge(merged), after: observeAll(live) });
    for (const option of [undefined, { ignoreValidation: true }]) {
      const intoLive = prepare(receiving, steps);
      const args = option ? [encode(merged), option] : [encode(merged)];
      const returned = intoLive.mergeIntoCurrentPosition(merged, option);
      mergeIntoCalls.push({ this: self, args, returns: returned, after: observeAll(intoLive) });
    }
  }
}

// 切り出す棋譜と今の手。入れ子の棋譜と確認で弾かれる手の棋譜は全部のノード、ほかは上の今の手。
const subtreeCalls = [];
const everyNode = (record) => nodesOf(record).map((_, index) => [["gotoNode", index]]);
for (const [record, stepsList] of [
  [nested, everyNode(nested)],
  [invalidMoves, everyNode(invalidMoves)],
  [keeping, stepsOf(keeping)],
  [incoming, everyNode(incoming)],
  [handicap, stepsOf(handicap)],
  [empty, stepsOf(empty)],
  [subject, stepsOf(subject)],
  ...records.filter((record) => record !== subject).slice(0, 5).map((record) => [record, stepsOf(record)]),
]) {
  for (const steps of stepsList) {
    const live = prepare(record, steps);
    subtreeCalls.push({ this: { ...encode(record), steps: encode(steps) }, args: [], returns: observeAll(live.getSubtree()) });
  }
}

export default {
  "Record.merge": mergeCalls,
  "Record.mergeIntoCurrentPosition": mergeIntoCalls,
  "Record.getSubtree": subtreeCalls,
};
