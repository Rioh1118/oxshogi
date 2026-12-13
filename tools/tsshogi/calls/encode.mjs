// 正解の値の書き方と、呼び出し1つを正解の1行にする組み立て。cargo test の側の読み書きは
// crates/oxshogi/tests/tsshogi_calls/codec.rs にあり、同じ形で読む。
//
// 値の書き方: enum は tsshogi の文字列のまま。`Piece` は [手番, 種類]、`Square` は [筋, 段]、`Board` は盤の SFEN、
// `Position` は手数の欄を 1 にした局面の SFEN（`Position.sfen`）、
// `Hand` は駒の種類ごとの丸めない枚数、`RecordMetadata` は入れた順の [キー, 値] の組を standard と custom に、
// エラーは { name, message, data }。片割れのサロゲートを持つ文字列は { utf16: [UTF-16 の単位] }（encode に渡した文字列と、
// 返したエラーの message・data だけ。木のコメントや見出しの値は素の文字列のままで、片割れがあると正解を読めない）。NaN などの有限でない数は { number: "NaN" }。
// 呼び出しの結果は、returns（null を含む値）、undefined（tsshogi が undefined を返した）、
// throws（投げたエラーの name と message）のどれか1つ。中身を書き換える呼び出しは、呼んだ後の値を after に足す。

import { Board, Hand, Move, Piece, Position, Record, RecordMetadata, Square } from "tsshogi";

export function encode(value) {
  if (value instanceof Position) {
    return value.sfen;
  }
  if (value instanceof Board) {
    return value.sfen;
  }
  // 枚数は丸めずに書く。負の枚数も書き換えた後の値として比べる。
  if (value instanceof Hand) {
    const counts = {};
    value.forEach((type, n) => {
      counts[type] = n;
    });
    return counts;
  }
  if (value instanceof Record) {
    return recordNames.has(value) ? { record: recordNames.get(value) } : { tree: treeOf(value) };
  }
  if (value instanceof RecordMetadata) {
    const pairs = (keys, get) => [...keys].map((key) => [key, get(key)]);
    return {
      standard: pairs(value.standardMetadataKeys, (key) => value.getStandardMetadata(key)),
      custom: pairs(value.customMetadataKeys, (key) => value.getCustomMetadata(key)),
    };
  }
  if (value instanceof Piece) {
    return [value.color, value.type];
  }
  if (value instanceof Square) {
    return [value.file, value.rank];
  }
  if (value instanceof Error) {
    return { name: value.name, message: encode(value.message), data: encode(value.data) };
  }
  // 片割れのサロゲートを持つ文字列は、JSON に書くと serde_json が読めないので、UTF-16 の単位の並びで書く
  // （CSA の `P+` の行を 4 単位ずつ切ったときのエラー、DIFF-024）。
  if (typeof value === "string" && !value.isWellFormed()) {
    return { utf16: Array.from({ length: value.length }, (_, i) => value.charCodeAt(i)) };
  }
  // JSON は NaN を null と書くので、tsshogi が NaN を返したこと（盤の外の段の `Square.usi`、DIFF-004）を書き分ける。
  if (typeof value === "number" && !Number.isFinite(value)) {
    return { number: String(value) };
  }
  if (Array.isArray(value)) {
    return value.map(encode);
  }
  if (value !== null && typeof value === "object") {
    return Object.fromEntries(Object.entries(value).map(([key, field]) => [key, encode(field)]));
  }
  return value;
}

function outcome(call) {
  try {
    const value = call();
    return value === undefined ? { undefined: true } : { returns: encode(value) };
  } catch (error) {
    return { throws: { name: error.name, message: error.message } };
  }
}

// 1つの呼び出し。`self` は中身を呼ぶ値で、関数と静的な中身には無い。
export function entry(self, args, call) {
  return { ...(self === undefined ? {} : { this: encode(self) }), args: args.map(encode), ...outcome(call) };
}

export const fn = (inputs, call) => inputs.map((input) => entry(undefined, [input], () => call(input)));
export const constant = (value) => [entry(undefined, [], () => value)];
export const method = (selves, call) => selves.map((self) => entry(self, [], () => call(self)));
export const methodWith = (selves, inputs, call) =>
  selves.flatMap((self) => inputs.map((input) => entry(self, [input], () => call(self, input))));
// 書き換えた後の値を結果にする。写してから書き換え、並べた値を変えない。
export const setter = (selves, inputs, copy, set) =>
  methodWith(selves, inputs, (self, input) => {
    const changed = copy(self);
    set(changed, input);
    return changed;
  });
export const copyPiece = (piece) => new Piece(piece.color, piece.type);
export const copySquare = (square) => new Square(square.file, square.rank);

// 中身を書き換える呼び出し。写してから呼び、結果に加えて、呼んだ後の値を after に書く。
export const mutator = (selves, argLists, copy, call) =>
  selves.flatMap((self) =>
    argLists.map((args) => {
      const changed = copy(self);
      const result = outcome(() => call(changed, ...args));
      return { this: encode(self), args: args.map(encode), ...result, after: encode(changed) };
    }),
  );
export const copyBoard = (board) => {
  const copied = new Board();
  copied.copyFrom(board);
  return copied;
};
export const copyHand = (hand) => {
  const copied = new Hand();
  copied.copyFrom(hand);
  return copied;
};
export const copyMove = (move) =>
  new Move(move.from, move.to, move.promote, move.color, move.pieceType, move.capturedPieceType);
export const copyMetadata = (metadata) => {
  const copied = new RecordMetadata();
  for (const key of metadata.standardMetadataKeys) {
    copied.setStandardMetadata(key, metadata.getStandardMetadata(key));
  }
  for (const key of metadata.customMetadataKeys) {
    copied.setCustomMetadata(key, metadata.getCustomMetadata(key));
  }
  return copied;
};

// 棋譜を正解の `this` や結果に書くとき、題材の棋譜は名前（`data/tests/` からのパス）で指し、木は #1 の正解
// （`data/tsshogi/<名前>.json`）に1度だけ書く。名前の無い棋譜は木をそのまま書く。
const recordNames = new WeakMap();
export const nameRecord = (record, name) => recordNames.set(record, name);

// 全部のノードを forEach の順に並べる。ノードは、この並びの添字で指す。
export function nodesOf(record) {
  const nodes = [];
  record.forEach((node) => nodes.push(node));
  return nodes;
}

// 木の入力の欄だけを、ノードごとに書く。手数・王手などノードから読む値は書かない。prev は並びの添字。
// 既定の値（空のコメントとしおり、0 の消費時間、undefined の利用者のデータ）は書かない。
export function treeNodesOf(record) {
  const nodes = nodesOf(record);
  const indexOf = new Map(nodes.map((node, index) => [node, index]));
  return nodes.map((node) => ({
    prev: node.prev ? indexOf.get(node.prev) : null,
    move: encode(node.move),
    ...(node.comment ? { comment: node.comment } : {}),
    ...(node.bookmark ? { bookmark: node.bookmark } : {}),
    ...(node.elapsedMs !== 0 ? { elapsedMs: encode(node.elapsedMs) } : {}),
    ...(node.customData !== undefined ? { customData: node.customData } : {}),
  }));
}

export const treeOf = (record) => ({
  initialPosition: record.initialPosition.sfen,
  metadata: encode(record.metadata),
  nodes: treeNodesOf(record),
});
