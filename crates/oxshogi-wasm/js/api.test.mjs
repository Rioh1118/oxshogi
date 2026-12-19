// 呼び出しの期待値（data/expected/calls/）が無い API を Node から呼ぶテストと、壊れた入力を渡しても同じインスタンスで
// 次の呼び出しが成功するテスト（要件 17）。期待値のある API は、calls.test.mjs などが期待値と比べる。

import assert from "node:assert/strict";
import { test } from "node:test";
import * as api from "./load.mjs";
import { expectedModules, subjectExpectations, subjectText } from "./expected.mjs";

const {
  createMoveByUSI,
  decodeRecordBytes,
  encodeRecordText,
  importCSA,
  importJKF,
  importJKFString,
  importKI2,
  importKIF,
  importRecord,
  importRecordBytes,
  importUSI,
  initialPositionTypeToSFEN,
  isCheckmate,
  isValidSFEN,
  jkfPresetToSFEN,
  kakinokiToMetadataKey,
  metadataKeyToKakinoki,
  listLegalMoves,
  listRuleViolations,
  parseUSIPV,
  pieceTypeToStringForBoard,
  positionFromSFEN,
  positionToSFEN,
  Record,
  RecordCursor,
} = api;

const HIRATE = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1";
const KIF = "手合割：平手\n   1 ７六歩(77)\n   2 ３四歩(33)\n   3 ２六歩(27)\n";

test("importRecord は形式を判定して読み、形式を返す", () => {
  const detected = importRecord(KIF);
  assert.equal(detected.format, "KIF");
  assert.equal(detected.encoding, undefined);
  assert.equal(detected.record, detected.record);
  assert.equal(detected.record.nodes().length, 4);
  assert.deepEqual(detected.skippedLines, []);
  assert.equal(importRecord("position startpos moves 7g7f").format, "USI");
  assert.equal(importRecord(HIRATE).format, "SFEN");
});

test("importRecordBytes は文字コードを判定して読み、文字コードを返す", () => {
  const sjis = encodeRecordText(KIF, "Shift_JIS");
  assert.ok(sjis instanceof Uint8Array);
  const detected = importRecordBytes(sjis);
  assert.equal(detected.encoding, "Shift_JIS");
  assert.equal(detected.format, "KIF");
  assert.equal(api.exportKIF(detected.record), api.exportKIF(importKIF(KIF).record));
});

test("decodeRecordBytes と encodeRecordText は文字コードを往復する", () => {
  for (const encoding of ["UTF-8", "Shift_JIS", "EUC-JP"]) {
    const decoded = decodeRecordBytes(encodeRecordText(KIF, encoding));
    assert.deepEqual(decoded, { text: KIF, encoding }, encoding);
  }
  assert.equal(decodeRecordBytes(new Uint8Array([0xff, 0xfe, 0x00, 0xd8])), undefined);
  assert.throws(() => encodeRecordText("☗😀", "Shift_JIS"), Error);
});

test("読んだ棋譜のカーソルは開始局面にいて、引くたびに別の写し", () => {
  const imported = importKIF(KIF);
  const cursor = imported.cursor;
  assert.notEqual(imported.cursor, cursor);
  assert.equal(cursor.current, imported.record.first);
  cursor.goto(imported.record, 3);
  assert.equal(imported.cursor.current, imported.record.first);
});

test("positionFromSFEN は盤を Square.index の順に、持ち駒を飛から歩の順に返す", () => {
  const view = positionFromSFEN("8k/9/9/9/9/9/9/9/K8 b 2Pr 1");
  assert.equal(view.board.length, 81);
  assert.deepEqual(view.board[0], null);
  assert.deepEqual(view.board[8], { color: "white", type: "king" });
  assert.deepEqual(view.board[72], { color: "black", type: "king" });
  assert.deepEqual(
    view.blackHand.map(({ type }) => type),
    ["rook", "bishop", "gold", "silver", "knight", "lance", "pawn"],
  );
  assert.equal(view.blackHand.find(({ type }) => type === "pawn").count, 2);
  assert.equal(view.whiteHand.find(({ type }) => type === "rook").count, 1);
  assert.equal(view.color, "black");
  assert.equal(view.checked, false);
  assert.equal(positionFromSFEN("not a sfen"), undefined);
});

// 期待値の値の中の、局面として読める文字列の全部。
function sfensInExpected() {
  const found = new Set();
  const walk = (value) => {
    if (typeof value === "string") {
      if (isValidSFEN(value)) found.add(value);
    } else if (value !== null && typeof value === "object") {
      for (const inner of Object.values(value)) walk(inner);
    }
  };
  for (const file of expectedModules()) walk(file.calls);
  return found;
}

const readers = { kif: importKIF, kifu: importKIF, ki2: importKI2, ki2u: importKI2, csa: importCSA };

function sfensInSubjects() {
  const found = new Set();
  for (const { input } of subjectExpectations()) {
    const extension = input.slice(input.lastIndexOf(".") + 1);
    const text = subjectText(input);
    const record = extension in readers ? readers[extension](text).record : importJKFString(text);
    for (const node of record.nodes()) found.add(record.nodeSfen(node.id));
  }
  return found;
}

const withoutPly = (sfen) => sfen.split(" ").slice(0, 3).join(" ");

test("期待値と題材の局面の全部で、positionToSFEN は positionFromSFEN の値から元の局面の SFEN に戻る", (t) => {
  const fromExpected = sfensInExpected();
  const fromSubjects = sfensInSubjects();
  t.diagnostic(`期待値の局面 ${fromExpected.size} 個、題材の局面 ${fromSubjects.size} 個`);
  // 読みが壊れて0件になったことを「違いが無い」と読ませないための下限。
  assert.ok(fromExpected.size >= 4000, String(fromExpected.size));
  assert.ok(fromSubjects.size >= 900, String(fromSubjects.size));
  for (const sfen of [...fromExpected, ...fromSubjects]) {
    const view = positionFromSFEN(sfen);
    assert.equal(positionToSFEN(view), view.sfen, sfen);
  }
  // 題材の局面は oxshogi が書いた SFEN で、手数の欄のほかは読み直しても変わらない。
  for (const sfen of fromSubjects) {
    assert.equal(withoutPly(positionToSFEN(positionFromSFEN(sfen))), withoutPly(sfen), sfen);
  }
});

const EMPTY_BOARD = Array(81).fill(null);
const hand = (entries) => entries.map(([type, count]) => ({ type, count }));

test("positionToSFEN は盤を positionFromSFEN と同じ升の順に読み、無い種類の持ち駒は 0 枚とする", () => {
  const board = [...EMPTY_BOARD];
  board[8] = { color: "white", type: "king" };
  board[72] = { color: "black", type: "king" };
  board[40] = { color: "white", type: "dragon" };
  assert.equal(
    positionToSFEN({ color: "white", board, blackHand: hand([["pawn", 18]]), whiteHand: hand([["gold", 1]]) }),
    "8k/9/9/9/4+r4/9/9/9/K8 w 18Pg 1",
  );
  assert.equal(positionToSFEN({ color: "black", board: EMPTY_BOARD, blackHand: [], whiteHand: [] }), "9/9/9/9/9/9/9/9/9 b - 1");
});

test("positionToSFEN は、81 升でない盤と、持ち駒にならない種類・負の枚数・同じ種類の2度目・読めない SFEN になる枚数を例外で断る", () => {
  const parts = (change) => ({ color: "black", board: EMPTY_BOARD, blackHand: [], whiteHand: [], ...change });
  assert.throws(() => positionToSFEN(parts({ board: EMPTY_BOARD.slice(1) })), /81 升/);
  assert.throws(() => positionToSFEN(parts({ board: [...EMPTY_BOARD, null] })), /81 升/);
  assert.throws(() => positionToSFEN(parts({ blackHand: hand([["king", 1]]) })), /持ち駒にならない/);
  assert.throws(() => positionToSFEN(parts({ whiteHand: hand([["promPawn", 1]]) })), /持ち駒にならない/);
  assert.throws(() => positionToSFEN(parts({ blackHand: hand([["pawn", -1]]) })), /負/);
  assert.throws(() => positionToSFEN(parts({ whiteHand: hand([["pawn", 1], ["pawn", 2]]) })), /2度/);
  assert.equal(positionToSFEN(parts({ blackHand: hand([["pawn", 99]]) })), "9/9/9/9/9/9/9/9/9 b 99P 1");
  assert.throws(() => positionToSFEN(parts({ blackHand: hand([["pawn", 100]]) })), /読めない/);
  assert.throws(() => positionToSFEN(parts({ color: "red" })));
});

// JKF の読み手が読む手合割の名前の全部（R-HC-003）。
const JKF_PRESETS = ["HIRATE", "KY", "KY_R", "KA", "HI", "HIKY", "2", "3", "4", "5", "5_L", "6", "7_L", "7_R", "8", "10"];

test("jkfPresetToSFEN は、JKF の読み手がその手合割で始める棋譜の開始局面を返す", () => {
  for (const preset of JKF_PRESETS) {
    const record = importJKF({ header: {}, initial: { preset }, moves: [{}] });
    assert.equal(jkfPresetToSFEN(preset), record.initialSfen, preset);
  }
  assert.equal(jkfPresetToSFEN("HIRATE"), initialPositionTypeToSFEN("standard"));
  assert.equal(jkfPresetToSFEN("10"), initialPositionTypeToSFEN("handicap10Pieces"));
  assert.equal(jkfPresetToSFEN("5_L"), "1nsgkgs2/9/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1");
  assert.equal(new Set(JKF_PRESETS.map(jkfPresetToSFEN)).size, JKF_PRESETS.length);
  assert.equal(jkfPresetToSFEN("OTHER"), undefined);
  assert.equal(jkfPresetToSFEN("hirate"), undefined);
  assert.equal(jkfPresetToSFEN(""), undefined);
});

test("pieceTypeToStringForBoard・kakinokiToMetadataKey・metadataKeyToKakinoki は名前に無い値を断る", () => {
  assert.equal(pieceTypeToStringForBoard("promSilver"), "全");
  assert.throws(() => pieceTypeToStringForBoard("queen"));
  assert.equal(kakinokiToMetadataKey("先手"), "blackName");
  assert.equal(kakinokiToMetadataKey("手合割"), undefined);
  assert.equal(metadataKeyToKakinoki("blackName"), "先手");
  assert.throws(() => metadataKeyToKakinoki("先手"));
});

test("listLegalMoves・isCheckmate・listRuleViolations は局面の SFEN から引く", () => {
  assert.equal(listLegalMoves(HIRATE).length, 30);
  // 頭金の詰み。
  assert.equal(isCheckmate("4k4/4G4/4P4/9/9/9/9/9/4K4 w - 1"), true);
  assert.equal(isCheckmate(HIRATE), false);
  assert.deepEqual(listRuleViolations("4k4/9/9/9/9/9/4P4/4P4/4K4 b - 1"), [
    { type: "doublePawn", color: "black", file: 5, squares: [{ file: 5, rank: 7 }, { file: 5, rank: 8 }] },
  ]);
});

test("parseUSIPV は読めた手と、読めなかった手の文字列を返す", () => {
  const parsed = parseUSIPV(HIRATE, ["7g7f", "3c3d", "9z9z", "2g2f"]);
  assert.equal(parsed.moves.length, 2);
  assert.equal(parsed.invalid, "9z9z");
  assert.equal(parseUSIPV(HIRATE, ["7g7f"]).invalid, null);
});

test("位置で引く関数は、ノード・局面・手順・USI を返し、着かない位置は理由を返す", () => {
  const record = importKIF(KIF).record;
  const path = { ply: 2, selections: [] };
  const found = record.findNode(path);
  assert.equal(found.missing, null);
  assert.deepEqual(record.nodePath(found.reached), path);
  assert.equal(record.positionAt(path), record.nodeSfen(found.reached));
  assert.deepEqual(
    record.lineThrough(path).map((row) => row.displayText),
    ["開始局面", "☗７六歩", "☖３四歩", "☗２六歩"],
  );
  assert.equal(record.usiAt(path), "position startpos moves 7g7f 3c3d");
  assert.equal(record.usiAt(path, { allMoves: true }), "position startpos moves 7g7f 3c3d 2g2f");
  assert.deepEqual(record.findNode({ ply: 9, selections: [] }).missing, { type: "noMove", ply: 4 });
  assert.throws(() => record.positionAt({ ply: 9, selections: [] }), /4 手目の手が無い/);
  assert.throws(() => record.findNode({ ply: 1, selections: [{ ply: 3, branchIndex: 1 }] }), Error);
});

test("judgeGameOutcome は詰みと最大手数を返し、終局でなければ undefined", () => {
  const mated = importUSI("position sfen 4k4/9/4P4/9/9/9/9/9/4K4 b G 1 moves G*5b").record;
  const cursor = new RecordCursor(mated);
  assert.equal(cursor.judgeGameOutcome(), undefined);
  cursor.goto(mated, 1);
  assert.deepEqual(cursor.judgeGameOutcome(), { type: "checkmate", winner: "black" });
  assert.deepEqual(cursor.judgeGameOutcome({ maxMoves: 1 }), { type: "checkmate", winner: "black" });
  const short = importUSI("position startpos moves 7g7f").record;
  const atEnd = new RecordCursor(short);
  atEnd.goto(short, 1);
  assert.deepEqual(atEnd.judgeGameOutcome({ maxMoves: 1 }), { type: "maxMoves" });
});

test("対局者名は、見出しの約束にそろえてから引く（空の値は無い値）", () => {
  const metadata = { standard: [["blackName", ""], ["blackShortName", "先"]], custom: [] };
  assert.equal(api.getBlackPlayerName(metadata), "先");
  assert.equal(api.getWhitePlayerName(metadata), undefined);
});

test("merge と mergeIntoCurrentPosition は新しい版を返し、前の版を変えない", () => {
  const base = importUSI("position startpos moves 7g7f 3c3d").record;
  const other = importUSI("position startpos moves 2g2f 8c8d").record;
  const before = api.exportJKFString(base);
  const cursor = new RecordCursor(base);
  const merged = base.merge(cursor, other);
  assert.equal(api.exportJKFString(base), before);
  assert.equal(merged.record.nodes().length, 5);
  assert.equal(merged.successCount, 2);
  assert.equal(merged.skipCount, 0);
  assert.throws(() => base.merge(new RecordCursor(base), new Record("9/9/9/9/9/9/9/9/9 b - 1")), Error);
});

test("壊れた入力は例外で返り、同じインスタンスで次の呼び出しが成功する（要件 17）", () => {
  const { proxy: revoked, revoke } = Proxy.revocable({}, {});
  revoke();
  const throwingMove = {
    get from() {
      throw new Error("getter が投げた");
    },
  };
  const broken = [
    () => importKIF("手合割：平手\n1 ７七歩(76)\n"),
    () => api.importKI2("▲７七歩\n"),
    () => api.importCSA("PI\n+\n+7776XX\n"),
    () => api.importJKFString("{"),
    () => api.importJKF({ header: {}, moves: [{}], initial: { preset: "UNKNOWN" } }),
    () => importUSI("position startpos moves 5e5d"),
    () => api.importUSEN("~0", 0, 0),
    () => importRecordBytes(new Uint8Array([0xff, 0xfe, 0x00, 0xd8])),
    () => encodeRecordText("😀", "EUC-JP"),
    () => api.doMove("not a sfen", createMoveByUSI(HIRATE, "7g7f")),
    () => api.listLegalMoves("9/9/9 b - 1"),
    () => api.formatMove(HIRATE, { from: "nothing" }),
    () => api.exportKIF(importKIF(KIF).record, { returnCode: "\t" }),
    () => api.initialPositionTypeToSFEN("unknown"),
    () => new Record("broken sfen"),
    () => importKIF(KIF).record.setCustomData(importKIF(KIF).record.first, () => 1),
    () => api.doMove(HIRATE, createMoveByUSI(HIRATE, "7g7f"), revoked),
    () => api.formatMove(HIRATE, throwingMove),
    () => api.getBlackPlayerName(revoked),
    () => api.importJKF(throwingMove),
  ];
  // 長さだけが大きく、要素を読むと投げる配列。配列のまま受けると、長さの分のメモリを確保したまま返さない。
  const hugeThrowing = new Proxy([], {
    get(target, key) {
      if (key === "length") return 1e6;
      if (typeof key === "string" && /^\d+$/.test(key)) throw new Error("要素の getter が投げた");
      return Reflect.get(target, key);
    },
  });
  const memoryBefore = api.wasm.memory.buffer.byteLength;
  for (let round = 0; round < 300; round += 1) {
    assert.throws(() => api.formatPV(HIRATE, hugeThrowing), Error);
    assert.throws(() => parseUSIPV(HIRATE, hugeThrowing), Error);
  }
  // 長さの分を確保して返さないと、300 回で 1GB を超えて増える。
  assert.ok(api.wasm.memory.buffer.byteLength - memoryBefore < 16 * 1024 * 1024);
  assert.equal(api.formatPV(HIRATE, [createMoveByUSI(HIRATE, "7g7f")]), "▲７六歩");
  // JS の側で投げる値（取り消した Proxy、投げる getter）は、WASM のスタックが戻らないと千回ほどで止まる。
  for (let round = 0; round < 1000; round += 1) {
    for (const run of broken.slice(-4)) assert.throws(run, Error, run.toString());
  }
  for (const run of broken) {
    assert.throws(run, Error, run.toString());
    // 次の呼び出しが同じインスタンスで成功する。
    assert.equal(importKIF(KIF).record.nodes().length, 4, run.toString());
  }
  // 読み手の例外は name・message・data と、行の番号を持つ。
  try {
    importKIF("手合割：平手\n1 ７七歩(76)\n");
    assert.fail("読めてしまった");
  } catch (error) {
    assert.ok(error instanceof Error);
    assert.equal(error.name, "InvalidMoveError");
    assert.equal(typeof error.data, "string");
    assert.equal(error.lineNumber, 2);
  }
});
