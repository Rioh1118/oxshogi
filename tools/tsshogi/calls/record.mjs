import {
  RecordMetadata,
  RecordMetadataKey,
  getBlackPlayerName,
  getBlackPlayerNamePreferShort,
  getWhitePlayerName,
  getWhitePlayerNamePreferShort,
} from "tsshogi";
import { entry, fn, constant, method, methodWith, mutator, copyMetadata, encode } from "./encode.mjs";
import { readSubjects } from "../subjects.mjs";

const metadataKeys = Object.values(RecordMetadataKey);

const metadataOf = (standard, custom = []) => {
  const metadata = new RecordMetadata();
  for (const [key, value] of standard) {
    metadata.setStandardMetadata(key, value);
  }
  for (const [key, value] of custom) {
    metadata.setCustomMetadata(key, value);
  }
  return metadata;
};

// 対局者名の関数の分かれ道: 名前・省略名・駒落ちの名前の、どれがあるかの 8 通り。先手と後手で同じ組を使う。
const playerNameMetadatas = [0, 1, 2, 3, 4, 5, 6, 7].map((bits) => {
  const has = (bit) => (bits & bit) !== 0;
  return metadataOf([
    ...(has(1) ? [[RecordMetadataKey.BLACK_NAME, "先手の名前"], [RecordMetadataKey.WHITE_NAME, "後手の名前"]] : []),
    ...(has(2) ? [[RecordMetadataKey.BLACK_SHORT_NAME, "先手略"], [RecordMetadataKey.WHITE_SHORT_NAME, "後手略"]] : []),
    ...(has(4) ? [[RecordMetadataKey.SHITATE_NAME, "下手の名前"], [RecordMetadataKey.UWATE_NAME, "上手の名前"]] : []),
  ]);
});

// 題材の棋譜の見出し。同じ見出しは1つにする。
const subjectMetadatas = [
  ...new Map(
    readSubjects()
      .filter(({ record }) => !(record instanceof Error))
      .map(({ record }) => [JSON.stringify(encode(record.metadata)), record.metadata]),
  ).values(),
];

const craftedMetadata = metadataOf(
  [
    [RecordMetadataKey.TITLE, "表題"],
    [RecordMetadataKey.AWARD, "受賞"],
  ],
  [
    ["", "空のキー"],
    ["独自", "値"],
  ],
);

// 1つ目は空の見出し（名前が1つも無い組）。
const metadatas = [...playerNameMetadatas, craftedMetadata, ...subjectMetadatas];
const sampleMetadatas = [playerNameMetadatas[0], playerNameMetadatas.at(-1), craftedMetadata, subjectMetadatas.at(-1)];
const customKeys = ["", "独自", "x", "先手", ...new Set(subjectMetadatas.flatMap((m) => [...m.customMetadataKeys]))];

export default {
  RecordMetadataKey: constant(RecordMetadataKey),
  getBlackPlayerName: fn(metadatas, getBlackPlayerName),
  getWhitePlayerName: fn(metadatas, getWhitePlayerName),
  getBlackPlayerNamePreferShort: fn(metadatas, getBlackPlayerNamePreferShort),
  getWhitePlayerNamePreferShort: fn(metadatas, getWhitePlayerNamePreferShort),
  "RecordMetadata.constructor": [entry(undefined, [], () => new RecordMetadata())],
  "RecordMetadata.standardMetadataKeys": method(metadatas, (metadata) => [...metadata.standardMetadataKeys]),
  "RecordMetadata.getStandardMetadata": methodWith(sampleMetadatas, metadataKeys, (metadata, key) =>
    metadata.getStandardMetadata(key),
  ),
  // 空の値は消す。既にあるキーは並ぶ順を変えない。
  "RecordMetadata.setStandardMetadata": mutator(
    sampleMetadatas,
    [RecordMetadataKey.TITLE, RecordMetadataKey.BLACK_NAME, RecordMetadataKey.AWARD].flatMap((key) => [
      [key, "新しい値"],
      [key, ""],
    ]),
    copyMetadata,
    (metadata, key, value) => metadata.setStandardMetadata(key, value),
  ),
  "RecordMetadata.customMetadataKeys": method(metadatas, (metadata) => [...metadata.customMetadataKeys]),
  "RecordMetadata.getCustomMetadata": methodWith(sampleMetadatas, customKeys, (metadata, key) =>
    metadata.getCustomMetadata(key),
  ),
  "RecordMetadata.setCustomMetadata": mutator(
    sampleMetadatas,
    ["", "独自", "x"].flatMap((key) => [
      [key, "新しい値"],
      [key, ""],
    ]),
    copyMetadata,
    (metadata, key, value) => metadata.setCustomMetadata(key, value),
  ),
};
