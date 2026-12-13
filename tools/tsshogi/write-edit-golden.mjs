// 種を固定した乱数で作った棋譜の編集と今の手の操作の列を tsshogi の Record に流し、操作ごとの観測を
// crates/oxshogi/data/tsshogi-edits.json に書き出す（#88 の段2、#6）。cargo test は Node なしで読み、同じ列を Rust の
// `Record` と `RecordCursor` に流して比べる。
//
// 決めた列（calls/record-edit.mjs）は、操作1つを関数ごとの正解の呼び出し1つにし、`this` にそれまでの列を全部書く。乱数の列は
// 長いので同じ形では列の長さの2乗で大きくなる。列1つを1度だけ書き、操作ごとの観測を並べる別のファイルにする
// （data/tsshogi-paths.json と同じく、関数ごとの正解の外に置く）。
//
// 操作は、手を足す（次の手にある手・指せる手・特殊な指し手・確認で弾かれる手）、分岐を消す・並べ替える、今の手を動かす、
// 分岐を選ぶ、しおりを付けてそこへ移る、コメントと消費時間を書く。指し手は確認して指すものだけにする。確認せずに指した
// 手があると、tsshogi の jumpToBookmark が返らなくなることがある（DIFF-022）。名前だけの特殊な指し手は使わない（DIFF-010）。
//
// 観測は、操作の戻り値と、今の手（forEach の順の添字）・局面の SFEN・今のノードの王手と次の手番・棋譜の USI（`getUSI`）・最初の分岐と違う選択の
// ノード。JKF（`exportJKFString`）は、前に書いた JKF から変わったときだけ、文字列でなく値で書く（文字列にすると引用符の
// エスケープの分だけ大きい。キーの順まで同じ文字列になることは、決めた列の正解で見る）。
//
// 種は calls/random.mjs と同じく OXSHOGI_RANDOM_SEED で替えられる。種と件数はファイルの `random` に書く。

import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { InitialPositionType, Position, Record, SpecialMoveType, exportJKFString, specialMove } from "tsshogi";
import { encode, nodesOf } from "./calls/encode.mjs";
import { createRandom, randomSettings } from "./calls/random.mjs";
import { applyStep, currentFlags, newMoves, opponentMoves, outcomeOf } from "./calls/record-edit.mjs";
import { observe } from "./calls/record-cursor.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const output = join(here, "..", "..", "crates", "oxshogi", "data", "tsshogi-edits.json");

const tsshogiVersion = JSON.parse(
  readFileSync(join(here, "node_modules", "tsshogi", "package.json"), "utf8"),
).version;

// 列の数と長さ。正解の大きさの予算（乱数の列で 1.6MB まで）に収まるように決めた。手元で広く探すときは、種と一緒に
// OXSHOGI_EDIT_SEQUENCES・OXSHOGI_EDIT_STEPS で増やして作り直し、cargo test を流す。
function countOf(name, fallback) {
  const text = process.env[name];
  if (text === undefined) {
    return fallback;
  }
  const count = Number(text);
  if (!Number.isInteger(count) || count < 1) {
    throw new Error(`${name} must be a positive integer: ${text}`);
  }
  return count;
}
const settings = {
  seed: randomSettings.seed,
  sequences: countOf("OXSHOGI_EDIT_SEQUENCES", 24),
  steps: countOf("OXSHOGI_EDIT_STEPS", 80),
};

// 列を始める棋譜。手の無い平手と駒落ち（後手から指す）。
const starts = [
  InitialPositionType.STANDARD,
  InitialPositionType.HANDICAP_BISHOP,
  InitialPositionType.HANDICAP_ROOK,
  InitialPositionType.HANDICAP_2PIECES,
  InitialPositionType.HANDICAP_6PIECES,
];

// 特殊な指し手は、JKF に CSA の語で書けるものと、書けない（tsshogi も Rust もそこで書くのをやめる）もの。
const specialTypes = [
  SpecialMoveType.RESIGN,
  SpecialMoveType.INTERRUPT,
  SpecialMoveType.REPETITION_DRAW,
  SpecialMoveType.TIMEOUT,
  SpecialMoveType.WIN_BY_DEFAULT,
];
const bookmarks = ["A", "B", "C"];

// 操作の重みと、今の棋譜から操作を決める関数。決められなければ null（引き直す）。
function stepKinds(random) {
  const children = (record) => {
    const found = [];
    for (let p = record.current.next; p; p = p.branch) {
      found.push(p);
    }
    return found;
  };
  const length = (record) => record.length;
  return [
    [8, (record) => (children(record).length ? ["append", random.pick(children(record)).move] : null)],
    [24, (record) => (newMoves(record).length ? ["append", random.pick(newMoves(record))] : null)],
    [2, () => ["append", specialMove(random.pick(specialTypes))]],
    [2, (record) => (opponentMoves(record).length ? ["append", random.pick(opponentMoves(record))] : null)],
    [4, () => ["removeCurrentMove"]],
    [2, () => ["removeNextMove"]],
    [6, () => ["swapWithNextBranch"]],
    [6, () => ["swapWithPreviousBranch"]],
    [10, () => ["goBack"]],
    [5, () => ["goForward"]],
    [3, (record) => ["goto", random.below(length(record) + 3)]],
    [6, () => ["switchBranchByIndex", random.below(4)]],
    [6, (record) => ["gotoNode", random.below(nodesOf(record).length)]],
    [2, () => ["resetAllBranchSelection"]],
    [3, () => ["setBookmark", random.pick(bookmarks)]],
    [4, () => ["jumpToBookmark", random.pick([...bookmarks, "D"])]],
    [2, () => ["setComment", `コメント${random.below(10)}`]],
    [2, () => ["setElapsedMs", 1000 * random.below(120)]],
  ];
}

function pickStep(random, kinds, record) {
  const total = kinds.reduce((sum, [weight]) => sum + weight, 0);
  for (;;) {
    let at = random.below(total);
    const [, decide] = kinds.find(([weight]) => (at -= weight) < 0);
    const step = decide(record);
    if (step !== null) {
      return step;
    }
  }
}

function runSequence(random) {
  const position = new Position();
  position.reset(random.pick(starts));
  const record = new Record(position);
  const kinds = stepKinds(random);
  const steps = [];
  const observations = [];
  let lastJKF = exportJKFString(record);
  for (let i = 0; i < settings.steps; i++) {
    const step = pickStep(random, kinds, record);
    const result = applyStep(record, step);
    const nodes = nodesOf(record);
    const indexOf = new Map(nodes.map((node, index) => [node, index]));
    const { current, sfen, activeBranch } = observe(record, nodes, indexOf);
    const jkf = exportJKFString(record);
    observations.push({
      ...outcomeOf(result),
      current,
      sfen,
      ...currentFlags(record),
      usi: record.usi,
      activeBranch,
      ...(jkf !== lastJKF ? { jkf: JSON.parse(jkf) } : {}),
    });
    lastJKF = jkf;
    steps.push(step);
  }
  return { initialPosition: position.sfen, steps: encode(steps), observations };
}

const random = createRandom(settings.seed);
const sequences = Array.from({ length: settings.sequences }, () => runSequence(random));

// 列1つの操作と観測を1行ずつにする。差分で、どの操作の観測が変わったかを読める。
const rows = (items) => items.map((item) => `        ${JSON.stringify(item)}`).join(",\n");
const formatted = sequences.map(
  ({ initialPosition, steps, observations }) =>
    `    {\n      "initialPosition": ${JSON.stringify(initialPosition)},\n` +
    `      "steps": [\n${rows(steps)}\n      ],\n      "observations": [\n${rows(observations)}\n      ]\n    }`,
);
writeFileSync(
  output,
  `{\n  "tsshogi": ${JSON.stringify(tsshogiVersion)},\n  "random": ${JSON.stringify(settings)},\n` +
    `  "sequences": [\n${formatted.join(",\n")}\n  ]\n}\n`,
);
