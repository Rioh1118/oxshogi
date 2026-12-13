// 千日手の判定（#15）。tsshogi の `Record` の `repetition`・`getRepetitionCount`・`perpetualCheck` を、今の手の操作と編集の
// 列の各操作の後に引く。正解は crates/oxshogi/data/tsshogi-repetitions.json（write-repetition-golden.mjs が書く）。
//
// 回数は今の手を動かすたびに変わるので、関数ごとの正解（`this` にそれまでの列を全部書く形）では列の長さの2乗で大きくなる。
// data/tsshogi-edits.json と同じく、列1つを1度だけ書き、操作ごとの観測を並べる。列は3種類。
//
// - 題材の棋譜と record.mjs の作った棋譜の全部。開始局面から末端まで1手ずつ進み、分岐の末端へ跳ぶ
// - 千日手になる作った棋譜。先手が王手を続ける、後手が続ける、途中で王手が切れる、双方が続ける（確認せずに指す）、
//   消えた局面に別の手順で着き直す、後手から指す途中の局面、の6つ。4回目の手前と4回目、特殊な指し手の後、分岐、
//   戻る・消すを通る。ほかに、戻しても元の局面にならない手（自分の駒を取る手）を越えて行き来する棋譜
// - 種を固定した乱数の列。玉と飛だけの局面と平手から、玉と飛を動かす手と、今の手の操作と編集を混ぜる
//
// 観測は、操作の戻り値と、今の局面の SFEN、今の局面と開始局面の回数、`repetition`、`perpetualCheck`。

import { Color, Move, PieceType, Position, Record, Square, SpecialMoveType, specialMove } from "tsshogi";
import { encode, nodesOf, treeOf } from "./encode.mjs";
import { createRandom, randomSettings } from "./random.mjs";
import { applyStep, outcomeOf } from "./record-edit.mjs";
import { records, recordOfTree } from "./record.mjs";

// 棋譜を写し、全部の分岐点で最初の分岐を選んだ開始局面にする（Rust の `RecordCursor::new` と同じ状態）。
// DIFF-023: 確認で弾かれる手を組む途中で指して戻すと、局面と回数がずれたまま残る。Rust は開始局面から1回だけ数えて
// 始めるので、局面と回数を作り直してから流す。
function freshCopy(record) {
  const copied = recordOfTree(treeOf(record));
  copied.resetAllBranchSelection();
  copied.goto(0);
  copied._position = copied.initialPosition.clone();
  copied.repetitionCounts = {};
  copied.repetitionStart = {};
  copied.incrementRepetition();
  return copied;
}

function observeRepetition(record) {
  return {
    sfen: record.sfen,
    count: record.getRepetitionCount(record.position),
    startCount: record.getRepetitionCount(record.initialPosition),
    repetition: record.repetition,
    perpetualCheck: record.perpetualCheck,
  };
}

// `steps` の各要素は、操作か、今の棋譜から操作を作る関数。流しながら操作を決め、操作と観測を並べる。`afterStep` は
// 操作ごとに、それまでの操作の列と棋譜を受ける。
function run(this_, record, steps, afterStep = () => {}) {
  const written = [];
  const observations = [];
  for (const step of steps) {
    const decided = typeof step === "function" ? step(record) : step;
    const result = applyStep(record, decided);
    written.push(decided);
    observations.push({ ...outcomeOf(result), ...observeRepetition(record) });
    afterStep(written, record);
  }
  return { this: encode(this_), start: observeRepetition(freshCopy(this_)), steps: encode(written), observations };
}

// 題材の棋譜: 末端まで1手ずつ進み、分岐の末端（本譜の末端を除き最大 20）へ跳び、開始局面へ戻る。
function lineSteps(record) {
  const nodes = nodesOf(record);
  const leaves = nodes
    .map((node, index) => [node, index])
    .filter(([node]) => !node.next && !node.isFirstBranch)
    .slice(0, 20);
  let length = 0;
  for (let p = record.first; p.next; p = p.next) {
    length += 1;
  }
  return [
    ...Array.from({ length }, () => ["goForward"]),
    ["goForward"],
    ...leaves.map(([, index]) => ["gotoNode", index]),
    ["resetAllBranchSelection"],
    ["goto", 0],
  ];
}

const usi = (text, option) => (record) => {
  const move = record.position.createMoveByUSI(text);
  if (!move) {
    throw new Error(`指し手を作れない: ${text} ${record.position.sfen}`);
  }
  return option ? ["append", move, option] : ["append", move];
};
const repeat = (texts, times, option) => Array.from({ length: times }, () => texts.map((text) => usi(text, option))).flat();
const special = (type) => ["append", specialMove(type)];

// 作った棋譜。`expected` は最後の4回目の局面での `perpetualCheck` で、作った形が狙いの判定に当たることを確かめる。
// 千日手にならない棋譜は `expected` を持たない。
const BLACK_CHECKS = ["3b3a", "1a1b", "3a3b", "1b1a"];
const crafted = [
  {
    name: "先手が王手を続ける",
    sfen: "8k/6R2/9/9/9/9/9/9/K8 b - 1",
    steps: [
      ...repeat(BLACK_CHECKS, 2),
      // 3回目の局面で別の手を指して戻り、その次の分岐として続ける。
      usi("3b4b"),
      ["goBack"],
      ...repeat(BLACK_CHECKS, 1),
      // 4回目の局面で特殊な指し手を足す。開始局面へ戻って選んでいる分岐を辿り直し、特殊な指し手を消す。
      special(SpecialMoveType.REPETITION_DRAW),
      ["goto", 0],
      ["goto", 1000],
      ["switchBranchByIndex", 0],
      ["removeCurrentMove"],
      ["goBack"],
      ["goForward"],
    ],
    expected: Color.BLACK,
  },
  {
    name: "後手が王手を続ける",
    sfen: "8k/9/9/9/9/9/9/2r6/K8 w - 1",
    steps: [...repeat(["7h7i", "9i9h", "7i7h", "9h9i"], 3), ["goBack"], ["goForward"]],
    expected: Color.WHITE,
  },
  {
    name: "途中で王手が切れる",
    sfen: "8k/6R2/9/9/9/9/9/9/K8 b - 1",
    steps: [...repeat(["3b4b", "1a2a", "4b3b", "2a1a"], 1), ...repeat(BLACK_CHECKS, 2)],
    expected: null,
  },
  {
    // 開始局面のノードは王手でないので、繰り返しを開始局面から始めると後手が王手を続けていないことになる。1手目から始める。
    name: "双方が王手を続ける",
    sfen: "8k/9/9/8R/9/9/r8/9/K8 w - 1",
    steps: [usi("9g9f", { ignoreValidation: true }), ...repeat(["1d1c", "9f9g", "1c1d", "9g9f"], 3, { ignoreValidation: true })],
    expected: Color.BLACK,
  },
  {
    // 2手目の局面を戻って消し、別の手順で6手目に着き直す。最初に現れた手数は6手目になり、2手目の王手でない手を数えない。
    name: "消えた局面に着き直す",
    sfen: "8k/6R2/9/9/9/9/9/9/K8 b - 1",
    steps: [
      usi("9i9h"),
      usi("1a2a"),
      ["goBack"],
      ["goBack"],
      ...["9i8h", "1a2a", "8h8i", "2a1a", "8i9h", "1a2a"].map((text) => usi(text)),
      ...repeat(["3b3a", "2a1b", "3a3b", "1b2a"], 3),
    ],
    expected: Color.BLACK,
  },
  {
    // 自分の歩を取る手（確認せずに指す）は、戻しても元の局面にならない。戻ると、数えていない局面を減らす。
    name: "戻しても元に戻らない手",
    sfen: "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1",
    steps: [
      usi("7g7f"),
      usi("3c3d"),
      usi("2h2g", { ignoreValidation: true }),
      usi("8c8d"),
      ["goto", 0],
      ["goto", 1000],
      ["goBack"],
      ["goBack"],
      ["goForward"],
      ["switchBranchByIndex", 0],
      ["goto", 1],
      usi("3c3d"),
      ["goto", 1000],
    ],
  },
  {
    name: "後手から指す途中の局面",
    sfen: "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1",
    steps: [
      usi("5a4b"),
      ...repeat(["5i4h", "4b5a", "4h5i", "5a4b"], 3),
      ["gotoNode", 3],
      ["goto", 1000],
      ["setBookmark", "A"],
      ["goto", 0],
      ["jumpToBookmark", "A"],
    ],
    expected: null,
  },
];

// 関数ごとの正解（record.json）の呼び出し。`this` は棋譜とそれまでの操作の列（calls/record-cursor.mjs と同じ形）。
// 列の長さの2乗で大きくならないよう、作った棋譜で、同じ局面の3回目以上の状態と最後の状態でだけ書く。
const repetitionCalls = { "Record.repetition": [], "Record.getRepetitionCount": [], "Record.perpetualCheck": [] };

function craftedSequence({ name, sfen, steps, expected }) {
  const record = new Record(Position.newBySFEN(sfen));
  const start = new Record(Position.newBySFEN(sfen));
  const writeCalls = (written, record) => {
    if (record.getRepetitionCount(record.position) < 3 && written.length < steps.length) {
      return;
    }
    const self = { ...encode(start), steps: encode(written) };
    repetitionCalls["Record.repetition"].push({ this: self, args: [], returns: record.repetition });
    for (const position of [record.position, record.initialPosition]) {
      repetitionCalls["Record.getRepetitionCount"].push({
        this: self,
        args: [encode(position)],
        returns: record.getRepetitionCount(position),
      });
    }
    repetitionCalls["Record.perpetualCheck"].push({ this: self, args: [], returns: record.perpetualCheck });
  };
  const sequence = run(start, record, steps, writeCalls);
  const fourth = sequence.observations.findLast((observed) => observed.repetition);
  if (expected !== undefined && (!fourth || fourth.perpetualCheck !== expected)) {
    throw new Error(`${name}: 4回目の局面の perpetualCheck が ${expected} にならない`);
  }
  return { name, ...sequence };
}

// 作った棋譜の列。何度呼んでも、関数ごとの正解の呼び出しは1度だけ集める。
let craftedOnce;
function craftedSequences() {
  craftedOnce ??= crafted.map(craftedSequence);
  return craftedOnce;
}

// 乱数の列。玉と飛の手だけを指すので、同じ局面に戻りやすい。
const settings = { seed: randomSettings.seed, sequences: 16, steps: 120 };
const randomStarts = [
  "8k/6R2/9/9/9/9/9/9/K8 b - 1",
  "8k/9/9/9/9/9/9/2r6/K8 w - 1",
  "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1",
];
const bookmarks = ["A", "B"];

// 手番の側の玉と飛を、縦横に2升以内へ動かす手のうち、指せる手。
function kingAndRookMoves(position) {
  const moves = [];
  for (const from of Square.all) {
    const piece = position.board.at(from);
    if (!piece || piece.color !== position.color || ![PieceType.KING, PieceType.ROOK].includes(piece.type)) {
      continue;
    }
    for (const to of Square.all) {
      if (Math.abs(to.file - from.file) > 2 || Math.abs(to.rank - from.rank) > 2) {
        continue;
      }
      const move = position.createMove(from, to);
      if (move && position.isValidMove(move)) {
        moves.push(move);
      }
    }
  }
  return moves;
}

// 手番の側が2手前に動かした駒を、元の升へ戻す手。指せなければ null。同じ局面へ戻りやすくする。
function returningMove(record) {
  const own = record.current.prev;
  if (!own || !(own.move instanceof Move) || !(own.move.from instanceof Square) || own.move.promote) {
    return null;
  }
  const move = record.position.createMove(own.move.to, own.move.from);
  return move && record.position.isValidMove(move) ? move : null;
}

function stepKinds(random) {
  const children = (record) => {
    const found = [];
    for (let p = record.current.next; p; p = p.branch) {
      found.push(p);
    }
    return found;
  };
  return [
    [30, (record) => {
      const moves = kingAndRookMoves(record.position);
      return moves.length ? ["append", random.pick(moves)] : null;
    }],
    [100, (record) => {
      const move = returningMove(record);
      return move ? ["append", move] : null;
    }],
    [8, (record) => (children(record).length ? ["append", random.pick(children(record)).move] : null)],
    [2, () => special(random.pick([SpecialMoveType.REPETITION_DRAW, SpecialMoveType.RESIGN]))],
    [10, () => ["goBack"]],
    [10, () => ["goForward"]],
    [4, (record) => ["goto", random.below(record.length + 3)]],
    [4, (record) => ["gotoNode", random.below(nodesOf(record).length)]],
    [6, () => ["switchBranchByIndex", random.below(3)]],
    [3, () => ["removeCurrentMove"]],
    [2, () => ["removeNextMove"]],
    [2, () => [random.pick(["swapWithNextBranch", "swapWithPreviousBranch"])]],
    [2, () => ["setBookmark", random.pick(bookmarks)]],
    [3, () => ["jumpToBookmark", random.pick(bookmarks)]],
    [2, () => ["resetAllBranchSelection"]],
  ];
}

function randomSequence(random, kinds, sfen) {
  const total = kinds.reduce((sum, [weight]) => sum + weight, 0);
  const pick = (record) => {
    for (;;) {
      let at = random.below(total);
      const [, decide] = kinds.find(([weight]) => (at -= weight) < 0);
      const step = decide(record);
      if (step) {
        return step;
      }
    }
  };
  const steps = Array.from({ length: settings.steps }, () => pick);
  return run(new Record(Position.newBySFEN(sfen)), new Record(Position.newBySFEN(sfen)), steps);
}

export function repetitionGolden() {
  const lines = records.map((record) => run(record, freshCopy(record), lineSteps(freshCopy(record))));
  const craftedLines = craftedSequences();
  const random = createRandom(settings.seed);
  const kinds = stepKinds(random);
  const randomSequences = Array.from({ length: settings.sequences }, (_, at) =>
    randomSequence(random, kinds, randomStarts[at % randomStarts.length]),
  );
  return { random: settings, sequences: [...lines, ...craftedLines, ...randomSequences] };
}

// 関数ごとの正解の呼び出し。write-call-golden.mjs が record.json に並べる。
export default (() => {
  craftedSequences();
  return repetitionCalls;
})();
