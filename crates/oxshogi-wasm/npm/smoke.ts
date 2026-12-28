// インストールしたパッケージの型を、名前 `oxshogi` から参照できることを検査する。

import { importRecord, type DetectedRecord } from "oxshogi";

const detected: DetectedRecord = importRecord("");
// @ts-expect-error 引数は文字列だけ
importRecord(1);
export { detected };
