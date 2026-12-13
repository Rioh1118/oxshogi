import {
  InitialPositionSFEN,
  Move,
  Position,
  Record,
  RecordMetadata,
  RecordMetadataKey,
  getBlackPlayerName,
  getBlackPlayerNamePreferShort,
  getWhitePlayerName,
  getWhitePlayerNamePreferShort,
  SpecialMoveType,
  anySpecialMove,
  specialMove,
} from "tsshogi";
import { entry, fn, constant, method, methodWith, mutator, copyMetadata, encode, nameRecord, nodesOf, treeOf } from "./encode.mjs";
import { Square } from "tsshogi";
import { readSubjects } from "../subjects.mjs";

const metadataKeys = Object.values(RecordMetadataKey);

const metadataOf = (standard, custom = []) => {
  const metadata = new RecordMetadata();
  for (const [key, value] of standard) {
    metadata.setStandardMetadata(key, value);
  }
  for (const [key, value] of custom) {
    metadata.setCustomMetadata(key, value);
  }
  return metadata;
};

// 対局者名の関数の分かれ道: 名前・省略名・駒落ちの名前の、どれがあるかの 8 通り。先手と後手で同じ組を使う。
const playerNameMetadatas = [0, 1, 2, 3, 4, 5, 6, 7].map((bits) => {
  const has = (bit) => (bits & bit) !== 0;
  return metadataOf([
    ...(has(1) ? [[RecordMetadataKey.BLACK_NAME, "先手の名前"], [RecordMetadataKey.WHITE_NAME, "後手の名前"]] : []),
    ...(has(2) ? [[RecordMetadataKey.BLACK_SHORT_NAME, "先手略"], [RecordMetadataKey.WHITE_SHORT_NAME, "後手略"]] : []),
    ...(has(4) ? [[RecordMetadataKey.SHITATE_NAME, "下手の名前"], [RecordMetadataKey.UWATE_NAME, "上手の名前"]] : []),
  ]);
});

// 題材の棋譜。正解には名前で書き、木は #1 の正解にある。
const subjectRecords = readSubjects()
  .filter(({ record }) => !(record instanceof Error))
  .map(({ input, record }) => {
    nameRecord(record, input);
    return record;
  });

// 題材の棋譜の見出し。同じ見出しは1つにする。
const subjectMetadatas = [
  ...new Map(subjectRecords.map((record) => [JSON.stringify(encode(record.metadata)), record.metadata])).values(),
];

const craftedMetadata = metadataOf(
  [
    [RecordMetadataKey.TITLE, "表題"],
    [RecordMetadataKey.AWARD, "受賞"],
  ],
  [
    ["", "空のキー"],
    ["独自", "値"],
  ],
);

// 1つ目は空の見出し（名前が1つも無い組）。
const metadatas = [...playerNameMetadatas, craftedMetadata, ...subjectMetadatas];
const sampleMetadatas = [playerNameMetadatas[0], playerNameMetadatas.at(-1), craftedMetadata, subjectMetadatas.at(-1)];
const customKeys = ["", "独自", "x", "先手", ...new Set(subjectMetadatas.flatMap((m) => [...m.customMetadataKeys]))];

// 木の入力（`treeOf` の形）から、tsshogi の API で同じ木を組む。書き換える呼び出しの前に写すのに使う。
export function recordOfTree({ initialPosition, metadata, nodes }) {
  const record = new Record(Position.newBySFEN(initialPosition));
  for (const [key, value] of metadata.standard) {
    record.metadata.setStandardMetadata(key, value);
  }
  for (const [key, value] of metadata.custom) {
    record.metadata.setCustomMetadata(key, value);
  }
  const built = [record.first];
  nodes.forEach((node, index) => {
    if (index > 0) {
      record.gotoNode(built[node.prev]);
      record.append(node.move.from === undefined ? specialMoveOf(node.move) : moveOf(node.move), { ignoreValidation: true });
      built.push(record.current);
    }
    const target = built[index];
    target.comment = node.comment ?? "";
    target.bookmark = node.bookmark ?? "";
    target.customData = node.customData;
    target.setElapsedMs(node.elapsedMs ?? 0);
  });
  record.goto(0);
  return record;
}
const moveOf = (m) =>
  new Move(
    Array.isArray(m.from) ? new Square(...m.from) : m.from,
    new Square(...m.to),
    m.promote,
    m.color,
    m.pieceType,
    m.capturedPieceType,
  );
const specialMoveOf = (m) => (m.type === "any" ? anySpecialMove(m.name) : specialMove(m.type));
const copyRecord = (record) => recordOfTree(treeOf(record));

// 分岐・特殊な指し手・しおり・消費時間・利用者のデータの分かれ道を持つ棋譜。tsshogi の API で組む。
function craftRecord() {
  const record = new Record();
  const play = (usi) => record.append(record.position.createMoveByUSI(usi));
  play("7g7f");
  record.current.setElapsedMs(1500);
  record.current.comment = "初手";
  record.current.bookmark = "A";
  record.current.customData = { score: 120, pv: ["3c3d"] };
  play("3c3d");
  record.current.setElapsedMs(2000);
  record.current.customData = 0;
  record.append(SpecialMoveType.RESIGN);
  // 特殊な指し手の後には続けず、その前のノードの次（投了の兄弟）に足す。
  play("2g2f");
  record.current.customData = null;
  record.goto(1);
  play("8c8d");
  record.current.setElapsedMs(500);
  record.current.bookmark = "B";
  play("2g2f");
  record.current.bookmark = "A";
  record.current.customData = false;
  record.goto(1);
  record.append(anySpecialMove("封じ手"));
  record.goto(0);
  play("2g2f");
  play("8c8d");
  record.current.setElapsedMs(1250.5);
  record.append(SpecialMoveType.INTERRUPT);
  // 同じ手は足さない。
  record.goto(0);
  play("7g7f");
  // 子孫のある手の消費時間を後から書く。
  record.first.next.setElapsedMs(3000);
  record.first.comment = "開始局面のコメント";
  record.first.customData = "根";
  record.metadata.setStandardMetadata(RecordMetadataKey.TITLE, "作った棋譜");
  record.goto(0);
  return record;
}

// 後手から指す開始局面の棋譜。
function craftHandicapRecord() {
  const record = new Record(Position.newBySFEN(InitialPositionSFEN.HANDICAP_ROOK));
  for (const usi of ["3c3d", "7g7f", "2b7g+"]) {
    record.append(record.position.createMoveByUSI(usi));
    record.current.setElapsedMs(1000);
  }
  record.append(SpecialMoveType.TIMEOUT);
  record.goto(0);
  return record;
}

// 表示の文字列の分かれ道を持つ棋譜。２五の飛が動くと、２九の飛が同じ升へ利くようになる（指した後の局面で書くと
// 相対表記が付く）。反則勝ちと反則負けは、前のノードの手番で、どちらの反則負けかを書く。
function craftNotationRecord() {
  const record = new Record(Position.newBySFEN("4k4/9/9/9/7R1/9/9/9/4K2R1 b - 1"));
  record.append(record.position.createMoveByUSI("2e2c"));
  record.append(SpecialMoveType.FOUL_WIN);
  // 特殊な指し手の後には続けず、その前のノードの次（反則勝ちの兄弟）に足す。
  record.append(SpecialMoveType.FOUL_LOSE);
  record.goto(0);
  return record;
}

// 開始局面で王手がかかっている棋譜。開始局面のノードの王手は、局面によらず偽。
const checkedPosition = Position.newBySFEN("4k4/9/4G4/9/9/9/9/9/4K4 w - 1");

const craftedRecords = [new Record(), craftRecord(), craftHandicapRecord(), new Record(checkedPosition), craftNotationRecord()];
export const records = [...craftedRecords, ...subjectRecords];

// ノードの値を、棋譜1つにつき全部のノードの forEach の順の配列で書く。ノードはその並びの添字で書く。
// undefined は配列に書けないので { undefined: true } と書く。
function eachNode(read) {
  return records.map((record) => {
    const nodes = nodesOf(record);
    const indexOf = new Map(nodes.map((node, index) => [node, index]));
    const write = (value) =>
      value === undefined ? { undefined: true } : indexOf.has(value) ? indexOf.get(value) : value === null ? null : encode(value);
    return entry(record, [], () => nodes.map((node) => write(read(node))));
  });
}

// ノードの値を書き換える呼び出し。引数はノードの添字と値で、呼んだ後の木を after に書く。
function nodeMutator(cases, set) {
  return craftedRecords.slice(1, 3).flatMap((record) =>
    cases(record).map((args) => {
      const changed = copyRecord(record);
      const [index, ...values] = args;
      set(nodesOf(changed)[index], ...values);
      return { this: encode(record), args: args.map(encode), undefined: true, after: encode(changed) };
    }),
  );
}
const someNodeIndexes = (record) => [0, 1, nodesOf(record).length - 1];

export default {
  RecordMetadataKey: constant(RecordMetadataKey),
  getBlackPlayerName: fn(metadatas, getBlackPlayerName),
  getWhitePlayerName: fn(metadatas, getWhitePlayerName),
  getBlackPlayerNamePreferShort: fn(metadatas, getBlackPlayerNamePreferShort),
  getWhitePlayerNamePreferShort: fn(metadatas, getWhitePlayerNamePreferShort),
  "RecordMetadata.constructor": [entry(undefined, [], () => new RecordMetadata())],
  "RecordMetadata.standardMetadataKeys": method(metadatas, (metadata) => [...metadata.standardMetadataKeys]),
  "RecordMetadata.getStandardMetadata": methodWith(sampleMetadatas, metadataKeys, (metadata, key) =>
    metadata.getStandardMetadata(key),
  ),
  // 空の値は消す。既にあるキーは並ぶ順を変えない。
  "RecordMetadata.setStandardMetadata": mutator(
    sampleMetadatas,
    [RecordMetadataKey.TITLE, RecordMetadataKey.BLACK_NAME, RecordMetadataKey.AWARD].flatMap((key) => [
      [key, "新しい値"],
      [key, ""],
    ]),
    copyMetadata,
    (metadata, key, value) => metadata.setStandardMetadata(key, value),
  ),
  "RecordMetadata.customMetadataKeys": method(metadatas, (metadata) => [...metadata.customMetadataKeys]),
  "RecordMetadata.getCustomMetadata": methodWith(sampleMetadatas, customKeys, (metadata, key) =>
    metadata.getCustomMetadata(key),
  ),
  "RecordMetadata.setCustomMetadata": mutator(
    sampleMetadatas,
    ["", "独自", "x"].flatMap((key) => [
      [key, "新しい値"],
      [key, ""],
    ]),
    copyMetadata,
    (metadata, key, value) => metadata.setCustomMetadata(key, value),
  ),
  "Record.constructor": [
    entry(undefined, [], () => new Record()),
    ...[...Object.values(InitialPositionSFEN).map((sfen) => Position.newBySFEN(sfen)), checkedPosition].map((position) =>
      entry(undefined, [position], () => new Record(position)),
    ),
  ],
  "Record.metadata": method(records, (record) => record.metadata),
  "set Record.metadata": mutator(
    craftedRecords,
    [[metadatas.at(-1)], [new RecordMetadata()]],
    copyRecord,
    (record, metadata) => {
      record.metadata = metadata;
    },
  ),
  "Record.initialPosition": method(records, (record) => record.initialPosition),
  "Record.first": method(records, (record) => nodesOf(record).indexOf(record.first)),
  "Record.clear": mutator(
    craftedRecords,
    [[], [Position.newBySFEN(InitialPositionSFEN.HANDICAP_BISHOP)]],
    copyRecord,
    (record, position) => record.clear(position),
  ),
  "Record.bookmarks": method(records, (record) => record.bookmarks),
  "Record.forEach": method(records, (record) => {
    const nodes = nodesOf(record);
    const visited = [];
    record.forEach((node) => visited.push(nodes.indexOf(node)));
    return visited;
  }),
  "Node.prev": eachNode((node) => node.prev),
  "Node.next": eachNode((node) => node.next),
  "Node.branch": eachNode((node) => node.branch),
  "Node.comment": eachNode((node) => node.comment),
  "set Node.comment": nodeMutator(
    (record) => someNodeIndexes(record).flatMap((index) => [[index, "書いたコメント"], [index, "1行目\n2行目"], [index, ""]]),
    (node, comment) => {
      node.comment = comment;
    },
  ),
  "Node.bookmark": eachNode((node) => node.bookmark),
  "set Node.bookmark": nodeMutator(
    (record) => someNodeIndexes(record).flatMap((index) => [[index, "しおり"], [index, ""]]),
    (node, bookmark) => {
      node.bookmark = bookmark;
    },
  ),
  "Node.customData": eachNode((node) => node.customData),
  "set Node.customData": nodeMutator(
    (record) => someNodeIndexes(record).flatMap((index) => [[index, { a: [1, "x"] }], [index, 0], [index, null], [index, ""]]),
    (node, customData) => {
      node.customData = customData;
    },
  ),
  // 呼んだ後の木に加えて、全部のノードの合計の消費時間を書く。子孫の合計も変わる。
  "Node.setElapsedMs": craftedRecords.slice(1, 3).flatMap((record) =>
    someNodeIndexes(record).flatMap((index) =>
      [0, 700, 1234.5].map((ms) => {
        const changed = copyRecord(record);
        nodesOf(changed)[index].setElapsedMs(ms);
        return {
          this: encode(record),
          args: [index, ms],
          undefined: true,
          after: { ...encode(changed), totalElapsedMs: nodesOf(changed).map((node) => node.totalElapsedMs) },
        };
      }),
    ),
  ),
  "Node.ply": eachNode((node) => node.ply),
  "Node.branchIndex": eachNode((node) => node.branchIndex),
  "Node.nextColor": eachNode((node) => node.nextColor),
  "Node.move": eachNode((node) => node.move),
  "Node.isCheck": eachNode((node) => node.isCheck),
  "Node.sfen": eachNode((node) => node.sfen),
  "Node.displayText": eachNode((node) => node.displayText),
  "Node.timeText": eachNode((node) => node.timeText),
  "Node.hasBranch": eachNode((node) => node.hasBranch),
  "Node.isFirstBranch": eachNode((node) => node.isFirstBranch),
  "Node.isLastMove": eachNode((node) => node.isLastMove),
  "Node.elapsedMs": eachNode((node) => node.elapsedMs),
  "Node.totalElapsedMs": eachNode((node) => node.totalElapsedMs),
};
