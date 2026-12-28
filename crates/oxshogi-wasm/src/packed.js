// `packed.rs` が書いたバイト列から、JavaScript の値を組み立てる。
//
// 数はリトルエンディアンで書かれている。結果は serde-wasm-bindgen が作る値と一致させる。

// 番号で引く enum の値の名前と、形（構造体のフィールド名の並び）ごとの関数。
// Rust の側が番号を付け直すときは、同じ番号の定義をもう一度送るため、古い定義は上書きされる。
const names = [];
const shapes = [];

const decoder = new TextDecoder("utf-8", { ignoreBOM: true, fatal: true });
let bytes = null;
let view = null;
let at = 0;

// よく使う形は、オブジェクトリテラルで組み立てる。V8 と JavaScriptCore では、プロパティを1つずつ加えるより速い。
// キーは Rust の型のフィールドの順に書く。一致しない形は `assignFields` で組み立てるため、遅くなるが値は同じになる。
const LITERALS = {
  "file,rank": () => ({ file: value(), rank: value() }),
  "color,type": () => ({ color: value(), type: value() }),
  "type,count": () => ({ type: value(), count: value() }),
  "from,to,promote,color,pieceType,capturedPieceType": () => ({
    from: value(),
    to: value(),
    promote: value(),
    color: value(),
    pieceType: value(),
    capturedPieceType: value(),
  }),
  "sfen,color,board,blackHand,whiteHand,checked": () => ({
    sfen: value(),
    color: value(),
    board: value(),
    blackHand: value(),
    whiteHand: value(),
    checked: value(),
  }),
  "id,prev,next,branch,ply,branchIndex,nextColor,move,isCheck,comment,bookmark,elapsedMs,totalElapsedMs,timeText,hasBranch,isFirstBranch,isLastMove":
    () => ({
      id: value(),
      prev: value(),
      next: value(),
      branch: value(),
      ply: value(),
      branchIndex: value(),
      nextColor: value(),
      move: value(),
      isCheck: value(),
      comment: value(),
      bookmark: value(),
      elapsedMs: value(),
      totalElapsedMs: value(),
      timeText: value(),
      hasBranch: value(),
      isFirstBranch: value(),
      isLastMove: value(),
    }),
  "id,prev,next,branch,ply,branchIndex,nextColor,move,isCheck,comment,bookmark,customData,elapsedMs,totalElapsedMs,timeText,hasBranch,isFirstBranch,isLastMove":
    () => ({
      id: value(),
      prev: value(),
      next: value(),
      branch: value(),
      ply: value(),
      branchIndex: value(),
      nextColor: value(),
      move: value(),
      isCheck: value(),
      comment: value(),
      bookmark: value(),
      customData: value(),
      elapsedMs: value(),
      totalElapsedMs: value(),
      timeText: value(),
      hasBranch: value(),
      isFirstBranch: value(),
      isLastMove: value(),
    }),
  "node,sfen,displayText": () => ({ node: value(), sfen: value(), displayText: value() }),
};

const literalsUsed = new Set();
const assignedShapes = new Set();

/** テスト用。使われなかったリテラルと、`assignFields` で組み立てた形を返す。 */
export function shapeUsage() {
  return {
    unusedLiterals: Object.keys(LITERALS).filter((keys) => !literalsUsed.has(keys)),
    assigned: [...assignedShapes],
  };
}

function assignFields(keys) {
  const count = keys.length;
  return () => {
    const object = {};
    for (let i = 0; i < count; i++) object[keys[i]] = value();
    return object;
  };
}

function u16() {
  const result = bytes[at] | (bytes[at + 1] << 8);
  at += 2;
  return result;
}

function u32() {
  const result = (bytes[at] | (bytes[at + 1] << 8) | (bytes[at + 2] << 16) | (bytes[at + 3] << 24)) >>> 0;
  at += 4;
  return result;
}

// 短い ASCII の文字列では、TextDecoder を呼ぶより速い。
const SHORT_TEXT = 64;

function text(length) {
  const end = at + length;
  if (length < SHORT_TEXT) {
    let result = "";
    let i = at;
    for (; i < end; i++) {
      const code = bytes[i];
      if (code > 0x7f) break;
      result += String.fromCharCode(code);
    }
    if (i === end) {
      at = end;
      return result;
    }
  }
  const result = decoder.decode(bytes.subarray(at, end));
  at = end;
  return result;
}

function defineShapes(defs) {
  let i = 0;
  const readU16 = () => {
    const result = defs[i] | (defs[i + 1] << 8);
    i += 2;
    return result;
  };
  while (i < defs.length) {
    const id = readU16();
    const count = readU16();
    const keys = [];
    for (let k = 0; k < count; k++) {
      const length = (defs[i] | (defs[i + 1] << 8) | (defs[i + 2] << 16) | (defs[i + 3] << 24)) >>> 0;
      i += 4;
      keys.push(decoder.decode(defs.subarray(i, i + length)));
      i += length;
    }
    const joined = keys.join(",");
    if (Object.hasOwn(LITERALS, joined)) {
      literalsUsed.add(joined);
      shapes[id] = LITERALS[joined];
    } else {
      assignedShapes.add(joined);
      shapes[id] = assignFields(keys);
    }
  }
}

function value() {
  switch (bytes[at++]) {
    case 0:
      return null;
    case 1:
      return undefined;
    case 2:
      return false;
    case 3:
      return true;
    case 4: {
      if (view === null) view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
      const result = view.getFloat64(at, true);
      at += 8;
      return result;
    }
    case 5:
      return bytes[at++];
    case 6: {
      const result = bytes[at] | (bytes[at + 1] << 8) | (bytes[at + 2] << 16) | (bytes[at + 3] << 24);
      at += 4;
      return result;
    }
    case 7:
      return text(u32());
    case 8:
      return names[u16()];
    case 9: {
      const id = u16();
      return (names[id] = text(u32()));
    }
    case 10: {
      const count = u32();
      const array = new Array(count);
      for (let i = 0; i < count; i++) array[i] = value();
      return array;
    }
    case 11: {
      const count = u32();
      const object = {};
      for (let i = 0; i < count; i++) {
        const key = value();
        object[key] = value();
      }
      return object;
    }
    case 12:
      return shapes[u16()]();
    case 13: {
      const count = u32();
      const map = new Map();
      for (let i = 0; i < count; i++) {
        const key = value();
        map.set(key, value());
      }
      return map;
    }
    case 14:
      return BigInt(text(u32()));
    case 15: {
      const length = u32();
      const copied = bytes.slice(at, at + length);
      at += length;
      return copied;
    }
    default:
      throw new Error(`packed: unknown tag ${bytes[at - 1]} at ${at - 1}`);
  }
}

/** `defs` の形の定義を記憶してから、`packed` の値を組み立てる。`packed` は WASM のメモリを直接参照する。 */
export function unpack(defs, packed) {
  if (defs.length !== 0) defineShapes(defs);
  bytes = packed;
  view = null;
  at = 0;
  try {
    return value();
  } finally {
    bytes = null;
    view = null;
  }
}

/** `packed` の配列を組み立て、要素を `target` の末尾に加える。`target` が `undefined` なら、組み立てた配列を返す。 */
export function unpackAppend(defs, packed, target) {
  const chunk = unpack(defs, packed);
  if (target === undefined) return chunk;
  for (let i = 0; i < chunk.length; i++) target.push(chunk[i]);
  return target;
}
