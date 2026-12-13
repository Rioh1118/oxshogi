import {
  InitialPositionSFEN,
  Position,
  Record,
  RecordMetadataKey,
  SpecialMoveType,
  exportJKF,
  exportJKFString,
  importJKF,
  importJKFString,
  specialMove,
} from "tsshogi";
import { encode } from "./encode.mjs";
import { shapeJkfStrings } from "./shapes.mjs";

// 題材の棋譜の JKF は、棋譜の正解（`data/tsshogi/<題材>.json` の `jkf`）にあり、棋譜の差分テスト
// （`tests/tsshogi_diff.rs`）が比べる。ここは、題材に無い形を作った入力で呼ぶ。
//
// 次の入力は並べない。tsshogi と違う結果を返すと決め、件のテストが受け持つ。
// - 名前だけの特殊な指し手（`封じ手` など）を持つ棋譜と、JKF の `FUUJITE`（DIFF-010）
// - 直前の手と同じ升へ動く手（取り返し）。tsshogi は升の同一性で `same` を決める（DIFF-013）
// - tsshogi の JKF の型に合わない値と、同じキーを2回書いたオブジェクト（DIFF-014）

// 読めなかったときは、読めなかったことだけを書く。エラーの文言は比べない（DIFF-015）。
function importOutcome(call) {
  const record = call();
  return record instanceof Error ? { returns: { error: true } } : { returns: encode(record) };
}

// 手を USI で並べて棋譜を作る。`[usi, 消費時間, コメント]` の組も書ける。
function recordOf(sfen, plays, setup = () => {}) {
  const record = new Record(Position.newBySFEN(sfen));
  for (const play of plays) {
    const [usi, elapsedMs, comment] = Array.isArray(play) ? play : [play];
    if (typeof usi === "string") {
      record.append(record.position.createMoveByUSI(usi), { ignoreValidation: true });
    } else {
      record.append(usi);
    }
    if (elapsedMs !== undefined) {
      record.current.setElapsedMs(elapsedMs);
    }
    if (comment !== undefined) {
      record.current.comment = comment;
    }
  }
  setup(record);
  record.goto(0);
  return record;
}

const STANDARD = InitialPositionSFEN.STANDARD;

// 本譜（全部の分岐点で最初の分岐）の手数 ply へ戻る。
function backToMainLine(record, ply) {
  record.resetAllBranchSelection();
  record.goto(ply);
}

// 分岐。1手目の分岐、入れ子の分岐、1手目が CSA の語の無い特殊な指し手（不戦勝）の空の変化、1手目が投了の変化。
function branchedRecord() {
  const record = recordOf(STANDARD, ["7g7f", "3c3d", "2g2f", "8c8d"]);
  backToMainLine(record, 0);
  record.append(record.position.createMoveByUSI("2g2f"));
  record.append(record.position.createMoveByUSI("8c8d"));
  backToMainLine(record, 1);
  record.append(record.position.createMoveByUSI("8c8d"));
  record.append(record.position.createMoveByUSI("2g2f"));
  backToMainLine(record, 2);
  record.append(record.position.createMoveByUSI("6g6f"));
  backToMainLine(record, 1);
  record.append(specialMove(SpecialMoveType.WIN_BY_DEFAULT));
  backToMainLine(record, 1);
  record.append(specialMove(SpecialMoveType.RESIGN));
  backToMainLine(record, 1);
  record.append(record.position.createMoveByUSI("1c1d"));
  backToMainLine(record, 0);
  return record;
}

// 特殊な指し手ごとに、1手指した後に置いた棋譜。先手番と後手番の両方。
const specialRecords = Object.values(SpecialMoveType)
  .filter((type) => type !== SpecialMoveType.START)
  .flatMap((type) => [
    recordOf(STANDARD, [specialMove(type)]),
    recordOf(STANDARD, ["7g7f", specialMove(type)]),
  ]);

const metadataRecord = recordOf(STANDARD, ["7g7f"], (record) => {
  record.metadata.setStandardMetadata(RecordMetadataKey.TOURNAMENT, "棋戦");
  record.metadata.setStandardMetadata(RecordMetadataKey.BLACK_NAME, "先手の名前");
  record.metadata.setStandardMetadata(RecordMetadataKey.MAX_MOVES, "256");
  record.metadata.setCustomMetadata("b", "英字");
  record.metadata.setCustomMetadata("2", "数字");
  record.metadata.setCustomMetadata("", "空のキー");
  record.metadata.setCustomMetadata("1", "数字");
  record.metadata.setCustomMetadata("01", "数字でない");
  record.metadata.setCustomMetadata("先手", "標準と同じ語");
});

// 分岐の中に分岐を 50 段入れた棋譜。各手数で、1つ目の子は端の歩の手で終わり、2つ目の子（分岐）が飛車を横に往復して続く。
// JKF では分岐1段が入れ子1段になり、serde_json の入れ子の上限（分岐 40 段）を超える。`exportJKF` の戻り値は入れ子が深く、
// 正解のファイルを cargo test の側の serde_json が読めないので、文字列で返す `exportJKFString` と `importJKFString` で呼ぶ。
function deeplyForkedRecord(depth) {
  const record = new Record();
  const plays = [["1g1f", "2h3h"], ["9c9d", "8b7b"], ["1g1f", "3h2h"], ["9c9d", "7b8b"]];
  for (let ply = 0; ply < depth; ply++) {
    const [ending, continuing] = plays[ply % plays.length];
    record.append(record.position.createMoveByUSI(ending));
    record.goBack();
    record.append(record.position.createMoveByUSI(continuing));
  }
  record.goto(0);
  return record;
}
const deeplyForked = deeplyForkedRecord(50);

const exportedRecords = [
  new Record(),
  ...Object.values(InitialPositionSFEN).map((sfen) => new Record(Position.newBySFEN(sfen))),
  // 手番と持ち駒のある、名前の無い開始局面。
  recordOf("lnsgk2nl/1r4gs1/p1pppp1pp/1p4p2/7P1/2P6/PP1PPPP1P/1SG4R1/LN2KGSNL w Bb 1", ["8d8e"]),
  recordOf("4k4/9/9/9/9/9/9/9/4K4 b 2r2b4g4s4n4l18p 1", ["P*5b"]),
  // 消費時間: 秒より細かい時間、1分・1時間を超える時間、負の時間、合計。
  recordOf(STANDARD, [
    ["7g7f", 1500],
    ["3c3d", 61000],
    ["2g2f", 3661999],
    ["8c8d", -1500],
    ["2f2e", 1234.5],
    ["8d8e", 5400000],
  ]),
  // コメント: 末尾の空白と改行を落とす。JS の空白（全角の空白、BOM）と JS の空白でない文字（U+0085）。
  recordOf(STANDARD, [
    ["7g7f", 0, "1行目\n2行目\n\n  "],
    ["3c3d", 0, "  "],
    ["2g2f", 0, "a\r\nb\r\n"],
    ["8c8d", 0, "全角の空白　"],
    ["2f2e", 0, "BOM﻿"],
    ["8d8e", 0, "次行\u0085"],
  ], (record) => {
    record.first.comment = "開始局面のコメント\n";
  }),
  branchedRecord(),
  ...specialRecords,
  metadataRecord,
  // 成る手・成らない手・成れない駒・打つ手、取る手（取り返しではない）。
  recordOf(STANDARD, ["7g7f", "3c3d", "8h2b+", "5a4b", "B*5e", "4b5a", "2b1a", "8c8d", "5e3c"]),
  recordOf("4k4/9/9/9/9/9/9/9/4K4 b G2S 1", ["G*5b", "5a4a", "5b5a", "4a3a", "S*2b", "3a2a", "2b3a", "2a1a"]),
  // 相対表記: 同じ升へ動ける金が3枚、盤にある駒と同じ駒を打つ手、馬が2枚。
  recordOf("4k4/9/9/9/9/3GGG3/3G1G3/4G4/4K4 b G 1", ["6f5e", "5a4a", "G*6f", "4a5a", "4g5g"]),
  recordOf("4k4/9/9/9/9/9/9/1+B5+B1/4K4 b - 1", ["8h5e"]),
  // 確認せずに指した手（歩が2升進む、相手の駒を動かす）。
  recordOf(STANDARD, ["7g7e", "2g2f"]),
];

// 読む JKF。`importJKF` には、見出しのキーの順を変えずに渡すため、JSON の文字列で書く。
const move = (color, piece, from, to, extra = {}) => ({
  move: { color, piece, ...(from ? { from: { x: from[0], y: from[1] } } : {}), ...(to ? { to: { x: to[0], y: to[1] } } : {}), ...extra },
});
const board = (rows) => rows;
const emptyHands = [{}, {}];
const jkfs = [
  { header: {}, moves: [] },
  { header: {}, moves: [{}] },
  // 開始局面のコメントと消費時間。
  { header: {}, moves: [{ comments: ["開始局面", "2行目"], time: { now: { m: 1, s: 2 }, total: { h: 0, m: 1, s: 2 } } }] },
  // 手合割の全部と、知らない手合割、空の initial、null。
  ...["HIRATE", "KY", "KY_R", "KA", "HI", "HIKY", "2", "4", "6", "8", "10", "3", "5", "OTHER", "hirate", ""].map((preset) => ({
    header: {},
    initial: { preset },
    moves: [{}],
  })),
  { header: {}, initial: null, moves: [{}] },
  { header: {}, initial: {}, moves: [{}] },
  // 開始局面の盤と持ち駒。盤が配列でない、筋の配列が短い、持ち駒に玉と成った駒、後手番、駒の無い升の書き方。
  {
    header: {},
    initial: {
      preset: "OTHER",
      data: {
        color: 1,
        board: board([
          [{ color: 1, kind: "KY" }, {}, { color: null, kind: null }, {}, {}, {}, {}, {}, { color: 0, kind: "KY" }],
          [],
          [{ kind: "OU" }],
          [{}, {}, {}, {}, {}, {}, {}, {}, { color: 0, kind: "OU" }],
          [{ color: 1, kind: "OU" }],
          [],
          [],
          [],
          [{}, {}, {}, {}, { color: 0, kind: "RY" }],
        ]),
        hands: [{ FU: 2, KI: 1, OU: 1, TO: 1 }, { HI: 1, KY: 0 }],
      },
    },
    moves: [{}, move(1, "HI", null, [5, 5]), move(0, "FU", null, [5, 4])],
  },
  { header: {}, initial: { preset: "OTHER", data: { color: 0, board: {}, hands: emptyHands } }, moves: [{}] },
  { header: {}, initial: { preset: "OTHER", data: null }, moves: [{}] },
  { header: {}, initial: { preset: "OTHER", data: { color: 0, board: [[], []], hands: emptyHands } }, moves: [{}] },
  // 手。打つ手、相対表記 H の打つ手、H でない相対表記で移動元の無い手、移動先の無い同の手、成る手、成れない駒の成る手、
  // 駒の無い升からの手、駒と手番が合わない手、確認せずに指す手。
  {
    header: {},
    moves: [
      {},
      move(0, "FU", [7, 7], [7, 6]),
      move(1, "FU", [3, 3], [3, 4]),
      move(0, "KA", [8, 8], [2, 2], { promote: true, capture: "KA" }),
      move(1, "GI", [3, 1], null, { same: true }),
      move(0, "KA", null, [5, 5], { relative: "H" }),
      move(1, "KI", [4, 1], [3, 2], { promote: true }),
      move(0, "HI", [2, 8], [2, 3], { promote: false }),
      move(1, "FU", [5, 3], [5, 5]),
    ],
  },
  { header: {}, moves: [{}, move(0, "FU", null, null, { same: true })] },
  { header: {}, moves: [{}, move(0, "FU", [7, 7], [7, 6]), move(1, "FU", null, [3, 4], { relative: "C" })] },
  { header: {}, moves: [{}, move(0, "FU", [5, 5], [5, 4])] },
  { header: {}, moves: [{}, move(1, "KI", [7, 7], [7, 6], { capture: "HI" }), move(0, "FU", [3, 3], [3, 4])] },
  { header: {}, moves: [{}, move(0, "FU", [5, 7], [5, 5])] },
  { header: {}, moves: [{}, move(0, "OU", null, [5, 5])] },
  { header: {}, moves: [{}, move(0, "OU", null, [5, 5], { relative: "" })] },
  // 特殊な指し手。CSA の語の全部、JKF の語で CSA に無いもの、知らない語、手と特殊な指し手を同じ要素に書いたもの、
  // 特殊な指し手の後に続く手、手の無い要素のコメントと消費時間。
  ...["TORYO", "CHUDAN", "SENNICHITE", "TIME_UP", "ILLEGAL_MOVE", "+ILLEGAL_ACTION", "-ILLEGAL_ACTION", "JISHOGI", "KACHI", "HIKIWAKE", "MAX_MOVES", "MATTA", "TSUMI", "FUZUMI", "ERROR", "XYZ"].flatMap(
    (special) => [
      { header: {}, moves: [{}, { special }] },
      { header: {}, moves: [{}, move(0, "FU", [7, 7], [7, 6]), { special }] },
    ],
  ),
  { header: {}, moves: [{}, { special: "" }] },
  { header: {}, moves: [{}, { ...move(0, "FU", [7, 7], [7, 6]), special: "TORYO" }] },
  { header: {}, moves: [{}, move(0, "FU", [7, 7], [7, 6]), { special: "TORYO" }, move(1, "FU", [3, 3], [3, 4])] },
  {
    header: {},
    moves: [
      {},
      move(0, "FU", [7, 7], [7, 6]),
      { comments: ["手の無い要素"], time: { now: { h: 1, m: 2, s: 3.5 }, total: { m: 0, s: 0 } } },
      move(1, "FU", [3, 3], [3, 4]),
    ],
  },
  // 分岐。空の変化、入れ子の変化、1手目が特殊な指し手の変化、手の無い要素から始まる変化、moves[0] の変化、
  // 本譜と同じ手の変化。
  {
    header: {},
    moves: [
      { forks: [[move(0, "FU", [2, 7], [2, 6])]] },
      {
        ...move(0, "FU", [7, 7], [7, 6]),
        forks: [
          [],
          [
            move(0, "FU", [2, 7], [2, 6], { forks: [[move(0, "FU", [5, 7], [5, 6])]] }),
            move(1, "FU", [8, 3], [8, 4], { forks: [[{ special: "TORYO" }], [move(1, "FU", [3, 3], [3, 4])]] }),
          ],
          [{ special: "CHUDAN" }],
          [{ comments: ["手の無い変化"] }, move(0, "FU", [1, 7], [1, 6])],
          [move(0, "FU", [7, 7], [7, 6]), move(1, "FU", [1, 3], [1, 4])],
        ],
      },
      move(1, "FU", [3, 3], [3, 4], { forks: [[move(1, "FU", [8, 3], [8, 4])]] }),
    ],
  },
  // 消費時間。時間の欄、秒の小数、null の時間。
  {
    header: {},
    moves: [
      {},
      { ...move(0, "FU", [7, 7], [7, 6]), time: { now: { h: 1, m: 2, s: 3 }, total: { h: 1, m: 2, s: 3 } } },
      { ...move(1, "FU", [3, 3], [3, 4]), time: { now: { h: null, m: 0, s: 1.5 }, total: { m: 0, s: 1.5 } } },
      { ...move(0, "FU", [2, 7], [2, 6]), time: null, comments: null, special: null, forks: null },
    ],
  },
  // 桁の多い秒の小数（#101）。最短の表記でも、serde_json の既定の読み方が正しく丸めた値から 1ulp ずれる値。
  {
    header: {},
    moves: [
      {},
      { ...move(0, "FU", [7, 7], [7, 6]), time: { now: { m: 0, s: 374.48700002000004 }, total: { h: 0, m: 0, s: 1004.9999999999999 } } },
      { ...move(1, "FU", [3, 3], [3, 4]), time: { now: { m: 0, s: 3239.3440004120002 }, total: { m: 0, s: 3239.3440004120002 } } },
      { ...move(0, "FU", [2, 7], [2, 6]), time: { now: { h: 0, m: 1857.8070002690001, s: 0 }, total: { h: 1382.0590008469999, m: 0, s: 0 } } },
    ],
  },
  // 見出し。標準の語・利用者の語・数字のキー・空の値。
  {
    header: { b: "英字", 先手: "先手の名前", 2: "数字", "": "空のキー", 棋戦: "", 1: "数字", "01": "数字でない", 先手省略名: "略" },
    moves: [{}],
  },
];

const strings = [
  "",
  "{",
  "null",
  "[]",
  "{}",
  '{"header":{}}',
  '{"moves":[{}]}',
  '{"header":{},"moves":[]}',
  '{"header":{},"moves":[null]}',
  '{"header":{},"moves":[{}],"extra":1}',
  '﻿{"header":{},"moves":[{}]}',
  ' {"header":{"後手":"後","先手":"先","3":"三"},"moves":[{"comments":["a"]}]} ',
  // 最短の表記より桁の多い秒の小数（#101）。JS の `JSON.parse` は正しく丸める
  '{"header":{},"moves":[{},{"move":{"color":0,"piece":"FU","from":{"x":7,"y":7},"to":{"x":7,"y":6}},"time":{"now":{"m":0,"s":21.2012645457527221},"total":{"m":0,"s":57.9121512351028815}}}]}',
  ...jkfs.map((jkf) => JSON.stringify(jkf)),
  ...shapeJkfStrings,
  exportJKFString(deeplyForked),
];

export default {
  exportJKF: exportedRecords.map((record) => ({ args: [encode(record)], returns: exportJKF(record) })),
  exportJKFString: [...exportedRecords, deeplyForked].map((record) => ({ args: [encode(record)], returns: exportJKFString(record) })),
  importJKF: jkfs.map((jkf) => {
    const text = JSON.stringify(jkf);
    return { args: [text], ...importOutcome(() => importJKF(JSON.parse(text))) };
  }),
  importJKFString: strings.map((text) => ({ args: [text], ...importOutcome(() => importJKFString(text)) })),
};
