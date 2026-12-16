# oxshogi (npm)

Shogi game records and rules for JavaScript and TypeScript, built from the
[oxshogi](https://github.com/Rioh1118/oxshogi) Rust library as WebAssembly. It
reads and writes KIF, KI2, CSA, JKF, SFEN and USEN, holds a game record as a
tree with branches, and judges legal moves, checkmate and rule violations. The
TypeScript types are generated from the Rust types. The documentation is in
Japanese.

将棋の棋譜とルールを、JavaScript と TypeScript から使うためのパッケージ。Rust のライブラリ oxshogi を WebAssembly にしたもので、TypeScript の型は Rust の型から作る。

## 入れ方

```bash
npm install oxshogi
```

## 使い方

使う前に、WebAssembly のモジュールを1回だけ初期化する。

ブラウザと、`new URL(…, import.meta.url)` を扱えるバンドラーでは、非同期で初期化する。

```js
import init, { importRecord } from "oxshogi";

await init();
const { format, record } = importRecord("手合割：平手\n   1 ７六歩(77)\n");
```

Node とテスト（vitest の `setupFiles` など）では、`.wasm` を読んで同期で初期化できる。

```js
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { initSync } from "oxshogi";

initSync({ module: readFileSync(fileURLToPath(import.meta.resolve("oxshogi/oxshogi_wasm_bg.wasm"))) });
```

関数と型は、パッケージの `oxshogi_wasm.d.ts` にある。

### 使い終えた棋譜のメモリ

棋譜の版（`Record`）が持つ WebAssembly の側のメモリは、JS の GC が版を集めたときに解放される。編集で作った版は前の版と大半を共有するので、`free()` を呼ばなくてよい。

別の棋譜を読み直すと、前の棋譜の版は何も共有しないまま、GC が集めるまで残る。GC は WebAssembly の側の大きさを知らないので急がず、WebAssembly のメモリは一度伸びると縮まない。大きい棋譜を何度も開き直すなら、使い終えた版と、読んだときに返った値（`importRecord` などが返すもの）の `free()` を呼べる。`free()` を呼んだ後のオブジェクトは使えない。

```js
const previous = importRecord(text);
// …別の棋譜を開くとき
previous.record.free();
previous.free();
```

## ライセンス

MIT。元にしたプロジェクトの表示は `LICENSE` と `NOTICE.md` に、WebAssembly のモジュールに組み込んだ Rust の crate の表示は `THIRD-PARTY-NOTICES.md` にある。
