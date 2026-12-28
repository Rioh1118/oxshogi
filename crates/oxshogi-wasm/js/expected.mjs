// WASM の回帰のテストに共通の処理。期待値は Rust のテストと同じファイルを使う。
//
// 期待値では、マス目を `[筋, 段]`、駒を `[手番, 種類]`、棋譜を `{ tree }` か `{ record: 題材 }` で表す。
// 詳しくは crates/oxshogi/tests/calls/codec.rs を参照。

import { readdirSync, readFileSync, statSync } from "node:fs";
import { exportJKFString, Record } from "./load.mjs";

const dataDir = new URL("../../oxshogi/data/", import.meta.url);
const expectedDir = new URL("expected/", dataDir);

export function readExpected(relative) {
  return JSON.parse(readFileSync(new URL(relative, expectedDir), "utf8"));
}

export function expectedModules() {
  return readdirSync(new URL("calls/", expectedDir))
    .filter((name) => name.endsWith(".json"))
    .sort()
    .map((name) => readExpected(`calls/${name}`));
}

// 題材を文字列にする。tests/support/subject_text.rs と同じく、UTF-8 として読めなければ Shift_JIS とみなす。
export function subjectText(input) {
  const bytes = readFileSync(new URL(`tests/${input}`, dataDir));
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return new TextDecoder("shift_jis").decode(bytes);
  }
}

export function subjectExpectations() {
  const root = new URL("subjects/", expectedDir);
  const found = [];
  const walk = (dir) => {
    for (const name of readdirSync(dir)) {
      const path = new URL(name, dir);
      if (statSync(path).isDirectory()) walk(new URL(`${name}/`, dir));
      else if (name.endsWith(".json")) found.push(JSON.parse(readFileSync(path, "utf8")));
    }
  };
  walk(root);
  return found.sort((a, b) => (a.input < b.input ? -1 : 1));
}

let subjectTrees;
function subjectTree(name) {
  subjectTrees ??= new Map(subjectExpectations().map((expected) => [expected.input, expected]));
  const expected = subjectTrees.get(name);
  if (!expected) throw new Error(`題材が無い: ${name}`);
  return expected;
}

// 期待値の形と、JavaScript の API の形を変換する。
export const square = ([file, rank]) => ({ file, rank });
export const squareOut = (s) => [s.file, s.rank];
export const piece = ([color, type]) => ({ color, type });
export const move = (m) => ({
  ...m,
  from: typeof m.from === "string" ? m.from : square(m.from),
  to: square(m.to),
});
export const moveOut = (m) => ({
  from: typeof m.from === "string" ? m.from : squareOut(m.from),
  to: squareOut(m.to),
  promote: m.promote,
  color: m.color,
  pieceType: m.pieceType,
  capturedPieceType: m.capturedPieceType,
});
// 特殊な指し手は `from` を持たない。
export const moveOrSpecial = (m) => ("from" in m ? move(m) : m);
export const moveOrSpecialOut = (m) => ("from" in m ? moveOut(m) : m);

// 期待値では、有限でない数を `{ number }` で表す。
export function numberArg(value) {
  return typeof value === "object" && value !== null ? Number(value.number) : value;
}
export function numberOut(value) {
  return Number.isFinite(value) ? value : { number: String(value) };
}

export const returns = (value) => ({ returns: value });
export const nothing = () => ({ undefined: true });
export const orUndefined = (value) => (value === undefined ? nothing() : returns(value));

// 期待値から棋譜を作り、期待値の順に並べたノードの識別子とともに返す。合法手かどうかは検査しない。
export function recordArg(json) {
  const tree = json.record !== undefined ? subjectTree(json.record) : json.tree;
  return recordFromTree(tree);
}

export function recordFromTree(tree) {
  let record = new Record(tree.initialPosition).setMetadata(tree.metadata);
  const ids = [];
  for (const node of tree.nodes) {
    let id;
    if (node.prev === null) {
      id = record.first;
    } else {
      const appended = record.appendAfter(ids[node.prev], moveOrSpecial(node.move), {
        ignoreValidation: true,
      });
      if (!appended) throw new Error(`足せない手: ${JSON.stringify(node.move)}`);
      record = appended.record;
      id = appended.node;
    }
    if (node.comment !== undefined) record = record.setComment(id, node.comment);
    if (node.bookmark !== undefined) record = record.setBookmark(id, node.bookmark);
    if (node.elapsedMs !== undefined) record = record.setElapsedMs(id, numberArg(node.elapsedMs));
    if (node.customData !== undefined) record = record.setCustomData(id, node.customData);
    ids.push(id);
  }
  return { record, ids };
}

export function recordOut(record) {
  const nodes = record.nodes();
  const index = new Map(nodes.map((node, at) => [node.id, at]));
  return {
    tree: {
      initialPosition: record.initialSfen,
      metadata: record.metadata,
      nodes: nodes.map((node) => {
        const written = {
          prev: node.prev === null ? null : index.get(node.prev),
          move: moveOrSpecialOut(node.move),
        };
        if (node.comment !== "") written.comment = node.comment;
        if (node.bookmark !== "") written.bookmark = node.bookmark;
        if (node.elapsedMs !== 0) written.elapsedMs = numberOut(node.elapsedMs);
        if (node.customData !== undefined) written.customData = node.customData;
        return written;
      }),
    },
  };
}

export const errorOut = (error) => ({ name: error.name, message: error.message, data: error.data });

// 編集できない理由の文（`RecordEditError` の `Display`）。期待値では `false` になる。
export const REFUSALS = {
  append: "その局面で指せない手",
  swapWithNextBranch: "次の分岐が無い",
  swapWithPreviousBranch: "前の分岐が無い",
  removeCurrentMove: "次の手が無い",
  removeNextMove: "次の手が無い",
};

// 操作を1つ行い、結果を期待値の形で返す。tests/calls/record.rs の `apply_step` に対応する。
export function applyStep(state, name, args) {
  const { cursor } = state;
  const arg = args[0];
  const current = cursor.current;
  const edit = (run) => {
    try {
      state.record = run(state.record);
      return returns(true);
    } catch (error) {
      return error.message === REFUSALS[name] ? returns(false) : { "edit failed": error.message };
    }
  };
  switch (name) {
    case "goBack":
      return returns(cursor.goBack(state.record));
    case "goForward":
      return returns(cursor.goForward(state.record));
    case "goto": {
      const reached = cursor.goto(state.record, arg);
      const at = state.record.node(cursor.current).ply;
      return reached === (at === arg) ? nothing() : { "goto returned": reached, ply: at };
    }
    case "gotoNode": {
      const target = arg.otherRecord ? new Record().first : state.record.nodes()[arg].id;
      return returns(cursor.gotoNode(state.record, target));
    }
    case "switchBranchByIndex":
    case "_switchBranchByIndex":
      return returns(cursor.switchBranchByIndex(state.record, arg));
    case "resetAllBranchSelection":
      return cursor.resetAllBranchSelection(state.record)
        ? nothing()
        : { "resetAllBranchSelection returned": false };
    case "jumpToBookmark":
      return returns(cursor.jumpToBookmark(state.record, arg));
    case "append":
      return edit((record) =>
        record.append(cursor, moveOrSpecial(arg), { ignoreValidation: args[1]?.ignoreValidation === true }),
      );
    case "swapWithNextBranch":
      return edit((record) => record.swapWithNextBranch(current, cursor));
    case "swapWithPreviousBranch":
      return edit((record) => record.swapWithPreviousBranch(current, cursor));
    case "removeCurrentMove":
      return edit((record) => record.removeCurrentMove(cursor));
    case "removeNextMove":
      return edit((record) => record.removeNextMove(current));
    case "setBookmark":
      state.record = state.record.setBookmark(current, arg);
      return nothing();
    case "setComment":
      state.record = state.record.setComment(current, arg);
      return nothing();
    case "setElapsedMs":
      state.record = state.record.setElapsedMs(current, arg);
      return nothing();
    default:
      return undefined;
  }
}

export const EDIT_NAMES = new Set(Object.keys(REFUSALS));

// 操作の後のカーソルの状態。tests/calls/record.rs の `observe` に対応する。
export function observe({ cursor, record }) {
  const nodes = record.nodes();
  const index = (id) => nodes.findIndex((node) => node.id === id);
  const moves = cursor.moves(record);
  return {
    current: index(cursor.current),
    sfen: cursor.sfen,
    moves: moves.length,
    movesLast: index(moves.at(-1).id),
    movesBefore: cursor.movesBefore(record).length,
    length: cursor.length(record),
    branchBegin: index(cursor.branchBegin(record)),
    activeBranch: nodes.flatMap((node, at) =>
      cursor.isActiveBranch(record, node.id) !== node.isFirstBranch ? [at] : [],
    ),
  };
}

// 編集の後の状態。tests/calls/record.rs の `observe_edit` に対応する。
export function observeEdit(state) {
  const observed = observe(state);
  const current = state.record.node(state.cursor.current);
  if (current) {
    observed.isCheck = current.isCheck;
    observed.nextColor = current.nextColor;
  }
  observed.usi = state.cursor.usi(state.record);
  observed.jkf = exportJKFString(state.record);
  return observed;
}

// 期待値の呼び出しに対応する、JavaScript の名前の一覧を読む。`js` は名前の配列か、公開しない理由の文字列。
export function jsNames() {
  return JSON.parse(readFileSync(new URL("js-names.json", import.meta.url), "utf8"));
}

// 期待値の呼び出しの名前に対応する、js-names.json の名前を返す。コンストラクタは、クラスの名前にも対応する。
export function namesOfCall(call) {
  const name = call.replace(/^set /, "").replace(/\(.*\)$/, "");
  return name.endsWith(".constructor") ? [name, name.slice(0, -".constructor".length)] : [name];
}
