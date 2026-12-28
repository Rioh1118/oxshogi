# oxshogi (npm)

Shogi game records and rules for JavaScript and TypeScript, built from the
[oxshogi](https://github.com/Rioh1118/oxshogi) Rust library as WebAssembly. It
reads and writes KIF, KI2, CSA, JKF, SFEN and USEN, holds a game record as a
tree with branches, and judges legal moves, checkmate and rule violations. The
TypeScript types are generated from the Rust types. The documentation is in
Japanese.

将棋の棋譜とルールを JavaScript と TypeScript から扱うパッケージです。Rust のライブラリ oxshogi を WebAssembly にビルドしたもので、TypeScript の型は Rust の型から生成しています。

## インストール

```bash
npm install oxshogi
```

## 使い方

ほかの関数を呼ぶ前に、WebAssembly のモジュールを1回だけ初期化します。

ブラウザと、`new URL(…, import.meta.url)` に対応したバンドラーでは、非同期で初期化します。

```js
import init, { importRecord } from "oxshogi";

await init();
const { format, record } = importRecord("手合割：平手\n   1 ７六歩(77)\n");
```

Node とテスト（vitest の `setupFiles` など）では、`.wasm` のファイルを読んで、同期で初期化できます。

```js
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { initSync } from "oxshogi";

initSync({ module: readFileSync(fileURLToPath(import.meta.resolve("oxshogi/oxshogi_wasm_bg.wasm"))) });
```

関数と型の説明は、パッケージの `oxshogi_wasm.d.ts` にあります。

### 使い終えた棋譜のメモリ

棋譜（`Record`）のデータは、WebAssembly のメモリに置かれます。JavaScript の GC が `Record` のオブジェクトを回収すると、このメモリも解放されます。棋譜を編集すると新しい `Record` が返りますが、データの大半は編集前の `Record` と共有されるため、`free()` を呼ぶ必要はありません。

別の棋譜を読んだ場合は、前の棋譜とデータを共有しません。前の棋譜のメモリは、GC が回収するまで残ります。GC は WebAssembly のメモリの使用量を考慮しないため、回収が遅れることがあります。また、WebAssembly のメモリは、一度増えると減りません。大きい棋譜を何度も開き直す場合は、使い終えた `Record` と、`importRecord` などの戻り値の `free()` を呼ぶと、すぐに解放できます。`free()` を呼んだオブジェクトは、その後は使えません。

```js
const previous = importRecord(text);
// …別の棋譜を開くとき
previous.record.free();
previous.free();
```

## ライセンス

MIT ライセンスです。元にしたプロジェクトの表示は `LICENSE` と `NOTICE.md` に、WebAssembly のモジュールに含まれる Rust の crate の表示は `THIRD-PARTY-NOTICES.md` にあります。
