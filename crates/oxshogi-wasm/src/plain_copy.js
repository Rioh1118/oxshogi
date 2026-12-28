// JavaScript の値を、getter や Proxy を含まない配列とオブジェクトに複製する。
//
// Rust からプロパティごとに `Reflect` を呼ぶと遅いため、全体を JavaScript で処理する。
// 数の書き方（`1e21`、`Infinity`）が Rust と異なるため、エラーの文は Rust の側で作る。

/** 複製できなかった理由。`kind` は `values.rs` の `CopyRefusal` に対応する。 */
class CopyFailure {
  constructor(kind, detail) {
    this.kind = kind;
    this.detail = detail;
  }
}

// `fail` で中断したことを表す値。`instanceof` は Proxy の処理を呼び出すため、同じ値かどうかで判定する。
const STOP = {};

/** `value` を複製する。`json` が真なら、JSON で表せる値だけを受け取る。複製できなければ `CopyFailure` を投げる。 */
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
    // 使わないプロパティに関数などがあっても読めるように、エラーにしない。使うプロパティなら、serde が値のない場合と同じに扱う。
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
  // `for...of` は、利用者が置き換えられるイテレータを呼び出すため使わない。
  for (let index = 0; index < end; index += 1) {
    copied.push(copyValue(Reflect.get(value, index), limits, depth + 1));
  }
  return copied;
}

function copyObject(value, limits, depth) {
  const copied = {};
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

// 別の realm の `Object.prototype` も認めるため、同じオブジェクトかどうかでは判定しない。
function isPlainPrototype(prototype) {
  if (prototype === null) return true;
  const grandparent = Reflect.getPrototypeOf(prototype);
  const own = Reflect.getOwnPropertyDescriptor(prototype, "hasOwnProperty");
  return grandparent === null && own !== undefined;
}
