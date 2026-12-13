// 書き手（exportKIF・exportKI2・exportBOD・exportCSA）の入力の棋譜。題材の棋譜（record.mjs の `records`）に無い形を、
// tsshogi の API で組む。kakinoki.mjs と csa.mjs が使う。

import {
  InitialPositionSFEN,
  Position,
  Record,
  RecordMetadataKey,
  SpecialMoveType,
  anySpecialMove,
} from "tsshogi";

const play = (record, usi, elapsedMs) => {
  record.append(record.position.createMoveByUSI(usi), { ignoreValidation: true });
  if (elapsedMs !== undefined) {
    record.current.setElapsedMs(elapsedMs);
  }
};

function recordOf(sfen, usiMoves = []) {
  const record = new Record(Position.newBySFEN(sfen));
  for (const usi of usiMoves) {
    play(record, usi);
  }
  return record;
}

// 終局の語の全部。先手が指した後（後手番）と、後手が指した後（先手番）の両方。KIF の語・KI2 の句・CSA の語と手番を見る。
const specialMoveTypes = Object.values(SpecialMoveType).filter((type) => type !== SpecialMoveType.START);
const specialMoveRecords = [["7g7f"], ["7g7f", "3c3d"]].flatMap((moves) =>
  specialMoveTypes.map((type) => {
    const record = recordOf(InitialPositionSFEN.STANDARD, moves);
    record.current.setElapsedMs(61000);
    record.append(type);
    record.current.setElapsedMs(2500);
    record.current.comment = "終局のコメント";
    record.goto(0);
    return record;
  }),
);

// 名前だけの特殊な指し手。封じ手、半角の空白のある名前、UTF-16 の2単位の字、幅の欄を越える長い名前。
const namedSpecialMoveRecords = ["封じ手", "名前 空白", "🍣", "とても長い名前の特殊な指し手"].map((name) => {
  const record = recordOf(InitialPositionSFEN.STANDARD, ["7g7f"]);
  record.append(anySpecialMove(name));
  record.current.comment = "後ろに分岐";
  // 名前だけの特殊な指し手の後ろの手は、その分岐になる。
  play(record, "3c3d");
  play(record, "2g2f");
  record.goto(0);
  return record;
});

// 開始局面。平手と駒落ち10種、tsshogi の知らない手合割5種（局面図で書く）、詰将棋、後手番で持ち駒のある局面、
// 持ち駒の枚数の書き方（2枚・10枚・18枚・19枚）。
const unknownHandicapSFENs = [
  "lnsgkgsn1/9/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1",
  "2sgkgsn1/9/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1",
  "1nsgkgs2/9/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1",
  "3gkgs2/9/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1",
  "2sgkg3/9/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1",
];
const positionRecords = [
  ...Object.values(InitialPositionSFEN).map((sfen) => recordOf(sfen)),
  ...unknownHandicapSFENs.map((sfen) => recordOf(sfen, ["5a5b"])),
  recordOf("4k4/9/9/9/9/9/9/9/4K4 w 2r2b4g4s4n4l18p 1"),
  recordOf("4k4/9/9/9/9/9/9/9/4K4 b RB2G2S2N2L10P2g2s2n2l8p 1"),
  recordOf("8k/9/9/9/9/9/9/9/K8 b 19p 1"),
  recordOf("lnsgkgsnl/1r5+B1/pppppp1pp/6p2/9/2P6/PP1PPPPPP/7R1/LNSGKGSNL w B 4"),
];

// 見出し。標準のキーの全部（KIF の並び）と、CSA の `$` のキーの分かれ道（棋戦が無いときの表題・作品名・発表誌、
// 持ち時間の V2.2 と V3.0 の形と、どちらでもない形、先手・後手の持ち時間、下手・上手の名前）。開始日時・終了日時・
// 対局日は CSA で tsshogi と違える（DIFF-021）ので、CSA の入力では csa.mjs が外す。
function metadataRecord(standard, custom = []) {
  const record = recordOf(InitialPositionSFEN.STANDARD, ["7g7f"]);
  for (const [key, value] of standard) {
    record.metadata.setStandardMetadata(key, value);
  }
  for (const [key, value] of custom) {
    record.metadata.setCustomMetadata(key, value);
  }
  return record;
}
const metadataRecords = [
  metadataRecord(
    Object.values(RecordMetadataKey).map((key) => [key, `値:${key}`]),
    [["独自", "値"], ["", "空のキー"]],
  ),
  metadataRecord([[RecordMetadataKey.TITLE, "表題"], [RecordMetadataKey.OPUS_NAME, "作品名"]]),
  metadataRecord([[RecordMetadataKey.OPUS_NAME, "作品名"], [RecordMetadataKey.PUBLISHED_BY, "発表誌"]]),
  metadataRecord([[RecordMetadataKey.PUBLISHED_BY, "発表誌"]]),
  metadataRecord([
    [RecordMetadataKey.SHITATE_NAME, "下手"],
    [RecordMetadataKey.UWATE_NAME, "上手"],
    [RecordMetadataKey.TIME_LIMIT, "00:25+00"],
    [RecordMetadataKey.BLACK_TIME_LIMIT, "600+10+0"],
    [RecordMetadataKey.WHITE_TIME_LIMIT, "各10分"],
  ]),
  metadataRecord([
    [RecordMetadataKey.BLACK_SHORT_NAME, "先手略"],
    [RecordMetadataKey.TIME_LIMIT, "300+0+10.5"],
    [RecordMetadataKey.WHITE_TIME_LIMIT, "1.5+.+0"],
  ]),
  metadataRecord([[RecordMetadataKey.TIME_LIMIT, "1:2+3"], [RecordMetadataKey.DATE, "2024/01/02"]]),
  metadataRecord([[RecordMetadataKey.TIME_LIMIT, "12:34+56\n"]]),
];

// コメント・しおり・消費時間。末尾の改行（1つ・2つ）、空の行、開始局面のコメントとしおり、秒より細かい時間と、時をまたぐ時間。
function annotatedRecord() {
  const record = recordOf(InitialPositionSFEN.STANDARD);
  record.first.comment = "開始局面のコメント\n";
  record.first.bookmark = "開始";
  play(record, "7g7f", 1500);
  record.current.comment = "1行目\n\n3行目\n\n";
  record.current.bookmark = "しおり";
  play(record, "3c3d", 3723000);
  record.current.comment = "\n";
  play(record, "8h2b+", 999);
  record.current.comment = "末尾の空白 ";
  play(record, "3a2b", 1000.5);
  record.goto(0);
  return record;
}

// 分岐と、KI2 の1行の6手の折り返し。本譜は 14 手、分岐は特殊な指し手の後・コメントの後・行の途中から出る。
function branchRecord() {
  const record = new Record();
  const mainLine = ["7g7f", "3c3d", "2g2f", "8c8d", "2f2e", "8d8e", "6i7h", "4a3b", "2e2d", "2c2d", "2h2d", "8e8f", "8g8f", "8b8f"];
  for (const usi of mainLine) {
    play(record, usi);
  }
  record.append(SpecialMoveType.RESIGN);
  record.goto(14);
  play(record, "P*2c");
  record.current.comment = "分岐のコメント";
  record.goto(3);
  play(record, "4a3b");
  record.current.comment = "途中の分岐";
  play(record, "6i7h");
  record.goto(1);
  play(record, "5c5d");
  record.current.bookmark = "分岐のしおり";
  record.goto(0);
  play(record, "2g2f");
  record.goto(0);
  return record;
}

// KI2 の表記の分かれ道（相対表記・成・不成・打・同）と、反則手が記録された棋譜（確認せずに指す）。
const notationRecords = [
  recordOf("4k4/9/9/9/7R1/9/9/9/4K2R1 b - 1", ["2e2c", "5a4a", "2i2e"]),
  recordOf(InitialPositionSFEN.STANDARD, ["7g7f", "3c3d", "8h2b+", "3a2b", "B*4e", "B*6e", "4e6c", "6e5d", "6c4a"]),
  recordOf("4k4/9/4P4/9/9/9/9/9/4K4 b S 1", ["5c5b+", "5a5b", "S*5c", "5b6a", "5c6b"]),
  // 二歩の打つ手。
  recordOf("4k4/9/9/9/9/9/4P4/9/4K4 b P 1", ["P*5e", "5a4a", "5g5f"]),
];

export const exportRecords = [
  ...specialMoveRecords,
  ...namedSpecialMoveRecords,
  ...positionRecords,
  ...metadataRecords,
  annotatedRecord(),
  branchRecord(),
  ...notationRecords,
];
