// 境目の差分テスト（関数）: tsshogi の関数を呼んだ正解（data/tsshogi-calls/）のうち、JS に出した関数の呼び出しを
// WASM の API で行い、正解と同じ値になるかを見る。呼び出しの読み方は Rust の tests/tsshogi_calls/ と同じ。
//
// JS に出していない tsshogi の名前の呼び出しは流さない。どの名前を出すかは docs/parity.md の「JS の名前」の列で、
// 出すと書いた名前の呼び出しを流し忘れると、下の「表で JS に出す名前の呼び出しを全部流す」が落ちる。

import assert from "node:assert/strict";
import { readdirSync } from "node:fs";
import { test } from "node:test";
import * as api from "./load.mjs";
import {
  applyStep,
  EDIT_NAMES,
  errorOut,
  move,
  moveOrSpecial,
  moveOrSpecialOut,
  moveOut,
  namesOfCall,
  nothing,
  parityRows,
  numberArg,
  numberOut,
  observe,
  observeEdit,
  orUndefined,
  piece,
  readData,
  recordArg,
  REFUSALS,
  recordOut,
  replaceLoneSurrogates,
  returns,
  square,
  squareOut,
  subjectText,
} from "./golden.mjs";

const { Record, RecordCursor } = api;

// 読んだ棋譜か、tsshogi と同じ name・message・data のエラー。読み飛ばした行は tsshogi に無いので比べない。
function imported(read) {
  try {
    return returns(recordOut(read().record));
  } catch (error) {
    return returns(errorOut(error));
  }
}

// DIFF-011: CSA の $EVENT は、Rust は棋戦、tsshogi は表題に入れる。
function keyedByTsshogi(outcome) {
  const standard = outcome.returns?.tree?.metadata?.standard;
  if (standard) {
    outcome.returns.tree.metadata.standard = standard.map(([key, value]) => [
      key === "tournament" ? "title" : key,
      value,
    ]);
  }
  return outcome;
}

// 崩した題材の文字列（tools/tsshogi/calls/broken-records.mjs の applyEdits）。位置と数は字で数える。
function brokenText(input) {
  if (typeof input === "string") return input;
  const chars = [...subjectText(input.subject)];
  for (const [at, removed, inserted] of input.edits) {
    chars.splice(at, removed, ...inserted);
  }
  return chars.join("");
}

// 改行。正解は LF と CR LF だけを並べる。無いか空なら LF。
const returnCode = (options) => (options?.returnCode ? options.returnCode : "\n");

const csaOptions = (options) => ({
  returnCode: returnCode(options),
  comment: options?.comment ?? "",
  v3: options?.v3 && {
    encoding: options.v3.encoding ?? "UTF-8",
    milliseconds: options.v3.milliseconds ?? false,
  },
});

// tsshogi の見出しの名前のうち、DIFF-021 で tsshogi と違えて書くもの（calls/csa.mjs が正解から消している）。
const CSA_DIFFERENT_KEYS = new Set(["startDatetime", "endDatetime", "date"]);

// 局面の値（positionFromSFEN）から、tsshogi の持ち駒の形（種類ごとの枚数のオブジェクト）を作る。
function handOut(counts) {
  const order = ["pawn", "lance", "knight", "silver", "gold", "bishop", "rook"];
  const byType = Object.fromEntries(counts.map(({ type, count }) => [type, count]));
  return Object.fromEntries(order.map((type) => [type, byType[type]]));
}

const editFrom = (json) => (typeof json[0] === "string" ? piece(json) : square(json));
const editTo = (json) => (typeof json === "string" ? json : square(json));
const positionChange = (json) => ({
  ...(json.move && { move: { from: editFrom(json.move.from), to: editTo(json.move.to) } }),
  ...(json.rotate && { rotate: square(json.rotate) }),
});

const view = (sfen) => api.positionFromSFEN(sfen);
const optional = (value, read) => (value === null || value === undefined ? undefined : read(value));

// 今の手と編集の呼び出し。this の棋譜で steps を流した後に呼ぶ（record.rs の cursor_call）。
function cursorCall(call, self, args) {
  const state = { record: recordArg(self).record };
  state.cursor = new RecordCursor(state.record);
  for (const [step, ...stepArgs] of self.steps) {
    if (applyStep(state, step, stepArgs) === undefined) return undefined;
  }
  const { record, cursor } = state;
  const nodes = record.nodes();
  const index = (id) => {
    const at = nodes.findIndex((node) => node.id === id);
    return at < 0 ? null : at;
  };
  switch (call) {
    case "Record.current":
      return returns(index(cursor.current));
    case "Record.position":
      return returns(cursor.position);
    case "Record.sfen":
      return returns(cursor.sfen);
    case "Record.moves":
      return returns(cursor.moves(record).map((node) => index(node.id)));
    case "Record.movesBefore":
      return returns(cursor.movesBefore(record).map((node) => index(node.id)));
    case "Record.length":
      return returns(cursor.length(record));
    case "Record.branchBegin":
      return returns(index(cursor.branchBegin(record)));
    case "Record.usi":
      return returns(cursor.usi(record));
    case "Record.getUSI":
      return returns(cursor.getUSI(record, args[0]));
    case "Node.activeBranch":
      return returns(nodes.map((node) => cursor.isActiveBranch(record, node.id)));
    case "Record.repetition":
      return returns(cursor.repetition);
    case "Record.getRepetitionCount":
      return returns(cursor.getRepetitionCount(args[0]));
    case "Record.perpetualCheck":
      return returns(cursor.perpetualCheck ?? null);
    default: {
      if (!call.startsWith("Record.")) return undefined;
      const name = call.slice("Record.".length);
      const previous = state.record;
      const before = JSON.stringify(recordOut(previous));
      const outcome = applyStep(state, name, args);
      if (outcome === undefined) return undefined;
      if (!EDIT_NAMES.has(name)) return { ...outcome, after: observe(state) };
      // 要件 7: 編集は、前の版を変えない。
      if (JSON.stringify(recordOut(previous)) !== before) return { "previous version changed": name };
      return { ...outcome, after: observeEdit(state) };
    }
  }
}

// 全部のノードの値を、正解の並びの順に配列で返す（record.rs の each_node）。
function eachNode(self, read) {
  const { record, ids } = recordArg(self);
  return returns(ids.map((id) => read(record.node(id), record, ids)));
}

function setNode(self, args, write) {
  const { record, ids } = recordArg(self);
  return { ...nothing(), after: recordOut(write(record, ids[args[0]], args[1])) };
}

// static Record.newByUSI の結果を縮めた値（record.rs の read_usi_json）。tsshogi の返す棋譜は今の手が最後の手にある。
function readUsi(data) {
  let record;
  try {
    record = api.importUSI(data).record;
  } catch (error) {
    return errorOut(error);
  }
  const cursor = new RecordCursor(record);
  // usize は wasm32 では 32 ビット。
  cursor.goto(record, 2 ** 32 - 1);
  const everything = {
    resign: true,
    repDraw: true,
    draw: true,
    timeout: true,
    break: true,
    win: true,
    allMoves: true,
  };
  return {
    usi: cursor.getUSI(record, everything),
    sfen: cursor.sfen,
    ply: record.node(cursor.current).ply,
  };
}

const nodeIndex = (ids) => (id) => {
  const at = ids.indexOf(id);
  return at < 0 ? null : at;
};

// 正解のファイルごとに、tsshogi の名前 → 呼び出し1つを WASM の API で行う関数。
// 返すのは正解と同じ形（{ returns } か { undefined: true }、書き換える呼び出しは after も）。
export const CALLS = {
  kakinoki: {
    importKIF: (_, [data]) => imported(() => api.importKIF(data)),
    importKI2: (_, [data]) => imported(() => api.importKI2(data)),
    formatKIFMove: (_, [played, options]) =>
      returns(
        api.formatKIFMove(move(played), {
          prev: optional(options?.prev, move),
          padding: options?.padding ?? false,
        }),
      ),
    exportKIF: (_, [record, options]) =>
      returns(
        api.exportKIF(recordArg(record).record, {
          returnCode: returnCode(options),
          comment: options?.comment ?? "",
        }),
      ),
    exportKI2: (_, [record, options]) =>
      returns(api.exportKI2(recordArg(record).record, { returnCode: returnCode(options) })),
    exportBOD: (_, [record, index, options]) => {
      const { record: built, ids } = recordArg(record);
      return returns(api.exportBOD(built, ids[index], returnCode(options)));
    },
  },
  csa: {
    importCSA: (_, [data]) => imported(() => api.importCSA(data)),
    formatCSAMove: (_, [played]) => returns(api.formatCSAMove(move(played))),
    exportCSA: (_, [record, options]) => {
      const built = recordArg(record).record;
      const metadata = built.metadata;
      const trimmed = built.setMetadata({
        standard: metadata.standard.filter(([key]) => !CSA_DIFFERENT_KEYS.has(key)),
        custom: metadata.custom,
      });
      return returns(api.exportCSA(trimmed, csaOptions(options)));
    },
  },
  jkf: {
    exportJKF: (_, [record]) => returns(api.exportJKF(recordArg(record).record)),
    exportJKFString: (_, [record]) => returns(api.exportJKFString(recordArg(record).record)),
    // DIFF-015: 読めなかったときは、読めなかったことだけを比べる。
    importJKF: (_, [data]) => {
      try {
        return returns(recordOut(api.importJKF(JSON.parse(data))));
      } catch {
        return returns({ error: true });
      }
    },
    importJKFString: (_, [data]) => {
      try {
        return returns(recordOut(api.importJKFString(data)));
      } catch {
        return returns({ error: true });
      }
    },
  },
  detect: {
    detectRecordFormat: (_, [data]) =>
      returns(api.detectRecordFormat(typeof data === "string" ? data : subjectText(data.subject))),
  },
  "broken-records": {
    importKIF: (_, [data]) => imported(() => api.importKIF(brokenText(data))),
    importKI2: (_, [data]) => imported(() => api.importKI2(brokenText(data))),
    importCSA: (_, [data]) => keyedByTsshogi(imported(() => api.importCSA(brokenText(data)))),
  },
  text: {
    formatSpecialMove: (_, [special, color]) =>
      returns(api.formatSpecialMove(special, optional(color, (c) => c))),
    formatMove: (_, [sfen, played, options]) =>
      returns(
        api.formatMove(sfen, move(played), {
          lastMove: optional(options?.lastMove, move),
          compatible: options?.compatible ?? false,
        }),
      ),
    formatPV: (_, [sfen, pv]) => returns(api.formatPV(sfen, pv.map(move))),
    parsePV: (_, [sfen, text]) => returns(api.parsePV(sfen, text).map(moveOut)),
    // tsshogi は [手の並び, InvalidMoveError] を返す。WASM は読めなかった手の文字列だけを返すので、同じ文のエラーに組む。
    parseMoves: (_, [sfen, text, lastMove]) => {
      const parsed = api.parseMoves(sfen, text, optional(lastMove, move));
      const error =
        parsed.invalid === null
          ? null
          : { name: "InvalidMoveError", message: `Invalid move: ${parsed.invalid}`, data: parsed.invalid };
      return returns([parsed.moves.map(moveOut), error]);
    },
  },
  move: {
    "Move.usi": (self) => returns(api.formatUSIMove(move(self))),
  },
  position: {
    initialPositionTypeToSFEN: (_, [type]) => returns(api.initialPositionTypeToSFEN(type)),
    "Position.board": (self) => returns(view(self).sfen.split(" ")[0]),
    "Position.color": (self) => returns(view(self).color),
    "Position.blackHand": (self) => returns(handOut(view(self).blackHand)),
    "Position.whiteHand": (self) => returns(handOut(view(self).whiteHand)),
    "Position.hand": (self, [color]) =>
      returns(handOut(color === "black" ? view(self).blackHand : view(self).whiteHand)),
    "Position.checked": (self) => returns(view(self).checked),
    "Position.sfen": (self) => returns(view(self).sfen),
    "Position.createMove": (self, [from, to]) =>
      returns(
        optional(api.createMove(self, typeof from === "string" ? from : square(from), square(to)), moveOut) ??
          null,
      ),
    "Position.createMoveByUSI": (self, [usi]) =>
      returns(optional(api.createMoveByUSI(self, usi), moveOut) ?? null),
    "Position.listAttackers": (self, [to]) => returns(api.listAttackers(self, square(to)).map(squareOut)),
    "Position.listAttackersByPiece": (self, [to, by]) =>
      returns(api.listAttackersByPiece(self, square(to), piece(by)).map(squareOut)),
    "Position.isPawnDropMate": (self, [played]) => returns(api.isPawnDropMate(self, move(played))),
    "Position.isValidMove": (self, [played]) => returns(api.isValidMove(self, move(played))),
    "Position.doMove": (self, [played, options]) => {
      const done = api.doMove(self, move(played), {
        ignoreValidation: options?.ignoreValidation === true,
      });
      return { returns: done !== undefined, after: done ?? self };
    },
    "Position.isValidEditing": (self, [from, to]) =>
      returns(api.isValidEditing(self, editFrom(from), editTo(to))),
    "Position.edit": (self, [change]) => {
      const edited = api.editPosition(self, positionChange(change));
      return { returns: edited !== undefined, after: edited ?? self };
    },
    "static Position.isValidSFEN": (_, [sfen]) => returns(api.isValidSFEN(sfen)),
    "static Position.newBySFEN": (_, [sfen]) => returns(view(sfen)?.sfen ?? null),
    "Position.constructor": () => returns(view(api.initialPositionTypeToSFEN("standard")).sfen),
    // tsshogi は読めない SFEN では局面を変えずに偽を返す。JS では前の SFEN を持ち続ける。
    "Position.resetBySFEN": (self, [sfen]) => {
      const reset = view(sfen);
      return { returns: reset !== undefined, after: reset?.sfen ?? self };
    },
    countJishogiPoint: (_, [sfen, color]) => returns(api.countJishogiPoint(sfen, color)),
    countJishogiDeclarationPoint: (_, [sfen, color]) =>
      returns(api.countJishogiDeclarationPoint(sfen, color)),
    judgeJishogiDeclaration: (_, [rule, sfen, color]) =>
      returns(api.judgeJishogiDeclaration(rule, sfen, color)),
  },
  record: {
    getBlackPlayerName: (_, [metadata]) => orUndefined(api.getBlackPlayerName(metadata)),
    getWhitePlayerName: (_, [metadata]) => orUndefined(api.getWhitePlayerName(metadata)),
    getBlackPlayerNamePreferShort: (_, [metadata]) =>
      orUndefined(api.getBlackPlayerNamePreferShort(metadata)),
    getWhitePlayerNamePreferShort: (_, [metadata]) =>
      orUndefined(api.getWhitePlayerNamePreferShort(metadata)),
    getNextColorFromUSI: (_, [usi]) => returns(api.getNextColorFromUSI(usi)),
    "static Record.newByUSI": (_, [usi]) => returns(readUsi(usi)),
    "Record.constructor": (_, args) => returns(recordOut(args.length ? new Record(args[0]) : new Record())),
    "Record.metadata": (self) => returns(recordArg(self).record.metadata),
    "set Record.metadata": (self, [metadata]) => ({
      ...nothing(),
      after: recordOut(recordArg(self).record.setMetadata(metadata)),
    }),
    "Record.initialPosition": (self) => returns(recordArg(self).record.initialSfen),
    "Record.first": (self) => {
      const { record, ids } = recordArg(self);
      return returns(nodeIndex(ids)(record.first));
    },
    "Record.clear": (self, args) => ({
      ...nothing(),
      after: recordOut(recordArg(self).record.clear(args[0])),
    }),
    "Record.bookmarks": (self) => returns(recordArg(self).record.bookmarks),
    "Record.forEach": (self) => {
      const { record, ids } = recordArg(self);
      return returns(record.nodes().map((node) => nodeIndex(ids)(node.id)));
    },
    "Node.prev": (self) => eachNode(self, (node, _, ids) => nodeIndex(ids)(node.prev)),
    "Node.next": (self) => eachNode(self, (node, _, ids) => nodeIndex(ids)(node.next)),
    "Node.branch": (self) => eachNode(self, (node, _, ids) => nodeIndex(ids)(node.branch)),
    "Node.comment": (self) => eachNode(self, (node) => node.comment),
    "set Node.comment": (self, args) => setNode(self, args, (r, id, value) => r.setComment(id, value)),
    "Node.bookmark": (self) => eachNode(self, (node) => node.bookmark),
    "set Node.bookmark": (self, args) => setNode(self, args, (r, id, value) => r.setBookmark(id, value)),
    "Node.customData": (self) => eachNode(self, (node) => (node.customData === undefined ? { undefined: true } : node.customData)),
    "set Node.customData": (self, args) =>
      setNode(self, args, (r, id, value) => r.setCustomData(id, value)),
    "Node.setElapsedMs": (self, [at, elapsedMs]) => {
      const { record, ids } = recordArg(self);
      const changed = record.setElapsedMs(ids[at], numberArg(elapsedMs));
      const after = recordOut(changed);
      after.totalElapsedMs = changed.nodes().map((node) => numberOut(node.totalElapsedMs));
      return { ...nothing(), after };
    },
    "Node.ply": (self) => eachNode(self, (node) => node.ply),
    "Node.branchIndex": (self) => eachNode(self, (node) => node.branchIndex),
    "Node.nextColor": (self) => eachNode(self, (node) => node.nextColor),
    "Node.move": (self) => eachNode(self, (node) => ("from" in node.move ? moveOut(node.move) : node.move)),
    "Node.isCheck": (self) => eachNode(self, (node) => node.isCheck),
    "Node.sfen": (self) => eachNode(self, (node, record) => record.nodeSfen(node.id)),
    "Node.displayText": (self) => eachNode(self, (node, record) => record.nodeDisplayText(node.id)),
    "Node.timeText": (self) => eachNode(self, (node) => node.timeText),
    "Node.hasBranch": (self) => eachNode(self, (node) => node.hasBranch),
    "Node.isFirstBranch": (self) => eachNode(self, (node) => node.isFirstBranch),
    "Node.isLastMove": (self) => eachNode(self, (node) => node.isLastMove),
    "Node.elapsedMs": (self) => eachNode(self, (node) => numberOut(node.elapsedMs)),
    "Node.totalElapsedMs": (self) => eachNode(self, (node) => numberOut(node.totalElapsedMs)),
  },
};

// this の棋譜で steps を流した版とカーソル。
function stepped(self) {
  const state = { record: recordArg(self).record };
  state.cursor = new RecordCursor(state.record);
  for (const [step, ...stepArgs] of self.steps) {
    if (applyStep(state, step, stepArgs) === undefined) throw new Error(`知らない操作 ${step}`);
  }
  return state;
}

const observeWithTree = (state) => ({ ...observe(state), tree: recordOut(state.record).tree });

// RecordMergeError::InitialPositionMismatch の文。tsshogi が偽を返す所。
const MERGE_MISMATCH = "開始局面が違う棋譜は合流できない";

// DIFF-025: WASM の書いた USEN と欄の番号を、tsshogi の書き方に読み替える（record_usen.rs の as_tsshogi_writes）。
function asTsshogiWrites(usen, branchIndex) {
  const [head, ...sections] = usen.split("~");
  let written = head;
  let moves = "0.";
  let endMark = "";
  let lastMovePly = 0;
  let pushed = 0;
  let currentSection = 0;
  for (const [index, section] of sections.entries()) {
    const [startText, sectionMoves, mark] = section.split(".");
    const start = Number(startText);
    if (index > 0 && start !== lastMovePly) {
      written += `~${moves}.${endMark}`;
      moves = `${start}.`;
      pushed += 1;
    }
    if (index === branchIndex) currentSection = pushed;
    moves += sectionMoves;
    if (sectionMoves !== "") lastMovePly = start + sectionMoves.length / 3;
    if (mark !== "") endMark = mark;
  }
  written += `~${moves}.${endMark}`;
  return [written, currentSection];
}

CALLS["record-merge"] = {
  "Record.merge": (self, [other]) => {
    const state = stepped(self);
    let merged;
    try {
      state.record = state.record.merge(state.cursor, recordArg(other).record).record;
      merged = true;
    } catch (error) {
      merged = error.message === MERGE_MISMATCH ? false : { "merge failed": error.message };
    }
    return { returns: merged, after: observeWithTree(state) };
  },
  "Record.mergeIntoCurrentPosition": (self, [other, option]) => {
    const state = stepped(self);
    let counts;
    try {
      const merged = state.record.mergeIntoCurrentPosition(state.cursor, recordArg(other).record, {
        ignoreValidation: option?.ignoreValidation === true,
      });
      state.record = merged.record;
      counts = { successCount: merged.successCount, skipCount: merged.skipCount };
    } catch (error) {
      counts = { "merge failed": error.message };
    }
    return { returns: counts, after: observeWithTree(state) };
  },
  "Record.getSubtree": (self) => {
    const state = stepped(self);
    const subtree = state.cursor.getSubtree(state.record);
    return returns(observeWithTree({ record: subtree.record, cursor: subtree.cursor }));
  },
};

CALLS["record-usen"] = {
  "Record.usen": (self) => {
    const state = stepped(self);
    const [usen, branchIndex] = state.cursor.usen(state.record);
    return returns(asTsshogiWrites(usen, branchIndex));
  },
  "static Record.newByUSEN": (_, [usen, branchIndex, ply]) => {
    let imported;
    try {
      imported = api.importUSEN(usen, branchIndex, ply);
    } catch (error) {
      // DIFF-026: . の無い欄で、tsshogi は TypeError を投げる。
      if (error.message === "USEN section must have moves.") {
        return { throws: { name: "TypeError", message: "Cannot read properties of undefined (reading 'length')" } };
      }
      return returns({ name: error.name, message: error.message });
    }
    const { record, cursor } = imported;
    const observed = { cursor: observe({ record, cursor }) };
    if (branchIndex === 0 && ply === 0) {
      const nodes = record.nodes();
      const index = (id) => nodes.findIndex((node) => node.id === id);
      observed.tree = {
        initialPosition: record.initialSfen,
        nodes: nodes.slice(1).map((node) => [index(node.prev), moveOrSpecialOut(node.move)]),
      };
    }
    return returns(observed);
  },
};

// 今の手を持つ呼び出し（this に steps がある）は cursorCall が受け持つ。
const CURSOR_CALLS = new Set([
  "Record.current",
  "Record.position",
  "Record.sfen",
  "Record.moves",
  "Record.movesBefore",
  "Record.length",
  "Record.branchBegin",
  "Record.usi",
  "Record.getUSI",
  "Node.activeBranch",
  "Record.repetition",
  "Record.getRepetitionCount",
  "Record.perpetualCheck",
  ...Object.keys(REFUSALS).map((name) => `Record.${name}`),
  ...[
    "goBack",
    "goForward",
    "goto",
    "gotoNode",
    "switchBranchByIndex",
    "_switchBranchByIndex",
    "resetAllBranchSelection",
    "jumpToBookmark",
  ].map((name) => `Record.${name}`),
]);

// 呼び出し1つを WASM の API で行う。JS に出していない名前は undefined。
export function callWithWasm(module, call, entry) {
  const self = entry.this;
  const args = entry.args ?? [];
  if (module === "record" && self?.steps !== undefined) {
    return CURSOR_CALLS.has(call) ? cursorCall(call, self, args) : undefined;
  }
  return CALLS[module]?.[call]?.(self, args);
}

// 正解のファイルの全部。モジュールの名前の順。
export function goldenModules() {
  const dir = new URL("../../oxshogi/data/tsshogi-calls/", import.meta.url);
  return readdirSync(dir)
    .filter((name) => name.endsWith(".json"))
    .sort()
    .map((name) => readData(`tsshogi-calls/${name}`));
}

// 正解1ファイルの、JS に出した名前の呼び出しを全部行い、違ったものと、行った数を返す。
export function differences(golden) {
  const found = [];
  let made = 0;
  for (const [call, entries] of Object.entries(golden.calls)) {
    for (const entry of entries) {
      const { this: _, args: __, ...rest } = entry;
      const expected = replaceLoneSurrogates(rest);
      let actual;
      try {
        actual = callWithWasm(golden.module, call, entry);
      } catch (error) {
        actual = { threw: `${error.name}: ${error.message}` };
      }
      if (actual === undefined) continue;
      made += 1;
      try {
        assert.deepStrictEqual(actual, expected);
      } catch {
        found.push(
          `${call} this=${JSON.stringify(entry.this)?.slice(0, 200)} args=${JSON.stringify(entry.args)?.slice(0, 200)}: ` +
            `tsshogi ${JSON.stringify(expected).slice(0, 400)}, WASM ${JSON.stringify(actual).slice(0, 400)}`,
        );
      }
    }
  }
  return { found, made };
}

test("JS に出した関数の呼び出しが全部 tsshogi と同じ", (t) => {
  const modules = goldenModules();
  // 正解のフォルダの読みが壊れて0件になったことを「違いが無い」と読ませないための下限。
  assert.ok(modules.length >= 19, String(modules.length));
  let total = 0;
  const failures = [];
  for (const golden of modules) {
    assert.equal(golden.tsshogi, "2.3.4", golden.module);
    const { found, made } = differences(golden);
    total += made;
    t.diagnostic(`${golden.module}: ${made} 件`);
    if (found.length > 0) {
      failures.push(`${golden.module}: tsshogi と ${found.length} 件違う。先頭の 10 件:\n${found.slice(0, 10).join("\n")}`);
    }
  }
  t.diagnostic(`流した呼び出し ${total} 件`);
  assert.deepEqual(failures, []);
});

// 関数・クラス・メンバーの名前（型だけの名前でない）。型だけの名前の行（`Move` の欄など）は、ほかの呼び出しの引数と
// 結果の値として比べる（tools/repo-check の KINDS_COMPARED_THROUGH_OTHER_CALLS と同じ考え）。
const callable = (name) => typeof api[name.split(".")[0]] === "function";

// 表で JS に出す関数・クラス・メンバーを書いた行に当たるのに、1件も流さない呼び出しの名前。
function callsNotMade(modules, rows) {
  const exposed = new Set(
    rows.filter((row) => Array.isArray(row.js) && row.js.some(callable)).map((row) => row.name),
  );
  return modules.flatMap((golden) =>
    Object.entries(golden.calls)
      .filter(([call]) => namesOfCall(call).some((name) => exposed.has(name)))
      .filter(([call, entries]) => entries.every((entry) => callWithWasm(golden.module, call, entry) === undefined))
      .map(([call]) => `${golden.module}: ${call}`),
  );
}

test("表で JS に出す名前の呼び出しを全部流す", () => {
  assert.deepEqual(callsNotMade(goldenModules(), parityRows()), []);
});

test("表で JS に出す名前に変えた行の呼び出しを流していなければ見つかる", () => {
  const rows = parityRows().map((row) => (row.name === "reverseColor" ? { ...row, js: ["formatMove"] } : row));
  assert.deepEqual(
    callsNotMade(
      goldenModules().filter((golden) => golden.module === "color"),
      rows,
    ),
    ["color: reverseColor"],
  );
});

test("正解の値を1つ変えると違いになる", () => {
  const golden = readData("tsshogi-calls/position.json");
  golden.calls = { "Position.doMove": [structuredClone(golden.calls["Position.doMove"][0])] };
  const entry = golden.calls["Position.doMove"][0];
  entry.after = entry.after.includes(" b ") ? entry.after.replace(" b ", " w ") : entry.after.replace(" w ", " b ");
  assert.equal(differences(golden).found.length, 1);
});

test("崩した題材の崩し方を外すと違いになる", () => {
  const golden = readData("tsshogi-calls/broken-records.json");
  const entry = golden.calls.importKIF.find(
    (candidate) => candidate.args[0].subject !== undefined && candidate.returns.tree === undefined,
  );
  golden.calls = { importKIF: [{ ...entry, args: [{ ...entry.args[0], edits: [] }] }] };
  assert.equal(differences(golden).found.length, 1);
});

test("編集の後の観測を変えると違いになる", () => {
  const golden = readData("tsshogi-calls/record.json");
  const entry = structuredClone(golden.calls["Record.append"][0]);
  entry.after.current += 1;
  golden.calls = { "Record.append": [entry] };
  assert.equal(differences(golden).found.length, 1);
});
