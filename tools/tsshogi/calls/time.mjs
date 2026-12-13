import { millisecondsToHHMMSS, millisecondsToMSS, secondsToHHMMSS, secondsToMSS } from "tsshogi";
import { fn } from "./encode.mjs";

// 時間の表示。桁の繰り上がりの端、時間が2桁と3桁、秒より細かい値、負の値、JS の数の文字列が指数になる値、有限でない値。
// -0 は JSON に 0 と書かれるので並べない（結果も 0 と同じ）。
const edges = [0, 1, 59, 60, 61, 599, 600, 3599, 3600, 3601, 35999, 36000, 86399, 86400, 359999, 360000];
const milliseconds = [
  ...edges.flatMap((seconds) => [seconds * 1000, seconds * 1000 + 999]),
  0.5,
  999.999,
  1500.5,
  -1,
  -1000,
  -61000,
  -3600000,
  1e12,
  2 ** 53,
  1e24,
  1e25,
  Number.MAX_VALUE,
  Number.MIN_VALUE,
  NaN,
  Infinity,
  -Infinity,
];
const seconds = [
  ...edges,
  0.5,
  1.5,
  59.5,
  61.25,
  0.1,
  0.000001,
  0.0000001,
  123456789.125,
  // 最短の桁の候補2つが、値からちょうど同じ距離にある値。JS は末尾が偶数の側を選ぶ。
  0.7216262817382812,
  24.837112426757812,
  -259.9475860595703,
  -0.5,
  -1,
  -59,
  -61,
  -3600,
  -3601,
  1e20,
  1e21,
  1e22,
  2 ** 53,
  Number.MAX_VALUE,
  Number.MIN_VALUE,
  NaN,
  Infinity,
  -Infinity,
];

export default {
  millisecondsToHHMMSS: fn(milliseconds, millisecondsToHHMMSS),
  millisecondsToMSS: fn(milliseconds, millisecondsToMSS),
  secondsToHHMMSS: fn(seconds, secondsToHHMMSS),
  secondsToMSS: fn(seconds, secondsToMSS),
};
