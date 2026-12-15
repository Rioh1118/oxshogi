// JS から受けた値を、利用者のコードを呼ばない新しい配列と素のオブジェクトに写す（`values.rs` の `plain_copy`）。
//
// Rust の側から欄ごとに `Reflect` を呼ぶと、欄1つで境界を約 10 回越える。ここで1回の呼び出しの中で写し切る。
// 利用者のコード（getter、Proxy の罠）が投げた例外は、ここで受けて `CopyFailure` に包み直す。
// 包まずに WASM の中を抜けると、Rust の借用の印とスタックが戻らない（要件 17）。
//
// 失敗の文言は Rust の側で作る。数の書き方（`1e21`、`Infinity`）が JS と Rust で違うため。

/** 写せなかった理由。`kind` は `values.rs` の `CopyRefusal` の名前。 */
class CopyFailure {
  constructor(kind, detail) {
    this.kind = kind;
    this.detail = detail;
  }
}

// 写すのを途中で止めたことを示す値。利用者が投げた値と見分けるのに `instanceof` を使うと Proxy の罠を呼ぶので、
// 同じ値かだけを見る。
const STOP = {};

/**
 * `value` を写す。`json` なら JSON で表せる値だけを受ける。
 *
 * 投げるのは `CopyFailure` だけ。
 */
export function plainCopy(value, json, maxDepth, maxArrayLength) {
  const limits = { json, maxDepth, maxArrayLength, failure: null };
  try {
    return copyValue(value, limits, 0);
  } catch (error) {
    throw error === STOP ? limits.failure : new CopyFailure("thrown", error);
  }
}

function fail(limits, kind, detail) {
  limits.failure = new CopyFailure(kind, detail);
  throw STOP;
}

function copyValue(value, limits, depth) {
  if (depth > limits.maxDepth) fail(limits, "tooDeep");
  if (value === null || typeof value === "string" || typeof value === "boolean") return value;
  if (value === undefined) {
    if (limits.json) fail(limits, "undefined");
    return value;
  }
  if (typeof value === "number") {
    if (limits.json && !Number.isFinite(value)) fail(limits, "nonFinite", value);
    return value;
  }
  if (typeof value !== "object") {
    // `T` の形に読む値では、関数・symbol・bigint は読まない欄の値として飛ばす（serde-wasm-bindgen も読まない欄は
    // 見ない）。読む欄にあれば、serde が無い値として扱う。
    if (!limits.json) return undefined;
    fail(limits, "notJsonType", typeof value);
  }
  const prototype = Reflect.getPrototypeOf(value);
  if (Array.isArray(value)) return copyArray(value, limits, depth);
  if (limits.json && !isPlainPrototype(prototype)) fail(limits, "notPlainObject");
  return copyObject(value, limits, depth);
}

function copyArray(value, limits, depth) {
  const length = Reflect.get(value, "length");
  const counted = typeof length === "number" ? length : 0;
  if (!(counted >= 0 && counted <= limits.maxArrayLength)) fail(limits, "arrayTooLong", counted);
  const copied = [];
  const end = Math.trunc(counted);
  for (let index = 0; index < end; index += 1) {
    copied.push(copyValue(Reflect.get(value, index), limits, depth + 1));
  }
  return copied;
}

function copyObject(value, limits, depth) {
  const copied = {};
  // `for...of` は利用者が書き換えられる配列の反復子を呼ぶので、添字で辿る。
  const keys = Reflect.ownKeys(value);
  for (let index = 0; index < keys.length; index += 1) {
    const key = keys[index];
    if (typeof key !== "string") continue;
    const descriptor = Reflect.getOwnPropertyDescriptor(value, key);
    if (descriptor === undefined) continue;
    if (Reflect.get(descriptor, "enumerable") !== true) continue;
    Reflect.set(copied, key, copyValue(Reflect.get(value, key), limits, depth + 1));
  }
  return copied;
}

// 素のオブジェクトの親か。`null` か、別の realm でもよい `Object.prototype`（親が `null` で `hasOwnProperty` を持つ）。
function isPlainPrototype(prototype) {
  if (prototype === null) return true;
  const grandparent = Reflect.getPrototypeOf(prototype);
  const own = Reflect.getOwnPropertyDescriptor(prototype, "hasOwnProperty");
  return grandparent === null && own !== undefined;
}
