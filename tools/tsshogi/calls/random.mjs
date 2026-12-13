// 種を固定した乱数で作る正解の入力。題材に無い形の局面と、崩した SFEN・USI の文字列（#88 の段1）。
//
// 乱数は Node の標準だけで作る（`Math.random` は種を固定できないので使わない）。同じ種からは、何度作っても同じ入力になる。
// 種と件数は、使う正解のファイルに `random` として書く。種を変えて新しい入力を探すのは手元で、`OXSHOGI_RANDOM_SEED` に
// 数を渡して正解を作り直し、`cargo test` を流す。違いが見つかったら、その入力を正解に残る形で足す。

import { InitialPositionType, Position, Square, handPieceTypes } from "tsshogi";

const seedFromEnv = process.env.OXSHOGI_RANDOM_SEED;

// 段1の入力の件数。正解の大きさの予算（段1で 2MB まで）に収まるように決めた。
export const randomSettings = {
  seed: seedFromEnv === undefined ? 0x6f78_7368 : Number(seedFromEnv),
  positions: 400,
  maxPlies: 150,
  movesPerPosition: 4,
  candidatesPerPosition: 4,
  brokenSFENs: 2000,
  brokenUSIMoves: 1000,
};

// splitmix32。32 ビットの状態を足して混ぜるだけで、Node の標準の演算で書ける。
export function createRandom(seed) {
  let state = seed >>> 0;
  const next = () => {
    state = (state + 0x9e3779b9) >>> 0;
    let z = state;
    z = Math.imul(z ^ (z >>> 16), 0x85ebca6b) >>> 0;
    z = Math.imul(z ^ (z >>> 13), 0xc2b2ae35) >>> 0;
    return (z ^ (z >>> 16)) >>> 0;
  };
  const below = (n) => (n <= 0 ? 0 : next() % n);
  return { next, below, pick: (items) => items[below(items.length)] };
}

// 乱数で進める開始局面。平手と駒落ちの全部。
const starts = [
  InitialPositionType.STANDARD,
  InitialPositionType.HANDICAP_LANCE,
  InitialPositionType.HANDICAP_RIGHT_LANCE,
  InitialPositionType.HANDICAP_BISHOP,
  InitialPositionType.HANDICAP_ROOK,
  InitialPositionType.HANDICAP_ROOK_LANCE,
  InitialPositionType.HANDICAP_2PIECES,
  InitialPositionType.HANDICAP_4PIECES,
  InitialPositionType.HANDICAP_6PIECES,
  InitialPositionType.HANDICAP_8PIECES,
  InitialPositionType.HANDICAP_10PIECES,
];

// 手番の側の、盤の中の升から動かす手と打つ手のうち、isValidMove が真の手。USI の文字列で並べる。
// 並べる順を tsshogi の作り方に頼らないので、tsshogi の版を上げても同じ種から同じ局面になる。
export function validMoves(position) {
  const moves = [];
  for (const from of Square.all) {
    const piece = position.board.at(from);
    if (!piece || piece.color !== position.color) {
      continue;
    }
    for (const to of Square.all) {
      const move = position.createMove(from, to);
      if (move) {
        moves.push(move, move.withPromote());
      }
    }
  }
  for (const type of handPieceTypes) {
    if (position.hand(position.color).count(type) > 0) {
      for (const to of Square.all) {
        const move = position.createMove(type, to);
        if (move) {
          moves.push(move);
        }
      }
    }
  }
  return moves
    .filter((move) => position.isValidMove(move))
    .sort((a, b) => (a.usi < b.usi ? -1 : a.usi > b.usi ? 1 : 0));
}

// 開始局面から、0〜maxPlies 手を乱数で選んで進めた局面。指せる手が無くなったら、そこで止める。
export function randomPositions(random, { positions, maxPlies }) {
  return Array.from({ length: positions }, () => {
    const position = new Position();
    position.reset(random.pick(starts));
    const plies = random.below(maxPlies + 1);
    for (let ply = 0; ply < plies; ply++) {
      const moves = validMoves(position);
      if (moves.length === 0) {
        break;
      }
      position.doMove(random.pick(moves));
    }
    return position;
  });
}

// 局面ごとに、指せる手からいくつかと、盤の中の升の組と持ち駒から作った手をいくつか（多くは指せない手）。
export function movesOnPositions(random, positions, { movesPerPosition, candidatesPerPosition }) {
  return positions.flatMap((position) => {
    const valid = validMoves(position);
    const chosen = Array.from({ length: Math.min(movesPerPosition, valid.length) }, () => random.pick(valid));
    const candidates = [];
    for (let i = 0; i < candidatesPerPosition; i++) {
      const from = random.below(4) === 0 ? random.pick(handPieceTypes) : random.pick(Square.all);
      const move = position.createMove(from, random.pick(Square.all));
      if (move) {
        candidates.push(random.below(2) === 0 ? move : move.withPromote());
      }
    }
    return [...chosen, ...candidates].map((move) => ({ position, move }));
  });
}

// 崩すときに差し込む語。SFEN と USI の記号と、数の端の値。
const tokens = [
  "+", "*", "/", "-", " ", "  ", "b", "w", "B", "W", "0", "1", "9", "10", "18", "19", "99", "100", "-1",
  "4294967296", "k", "K", "p", "P", "+p", "+K", "r", "R", "l", "g", "s", "n", "1a", "9i", "5e", "0a", "a", "j",
  "P*", "K*", "+P*", "ｂ", "　", "\t", "\n", "toString", "__proto__",
];

// 文字列を崩す。消す、語を差し込む、1字を替える、切り詰める、を 1〜4 回。
export function breakString(random, text) {
  let chars = [...text];
  const edits = 1 + random.below(4);
  for (let i = 0; i < edits; i++) {
    const length = chars.length;
    switch (random.below(5)) {
      case 0:
        if (length > 0) {
          const at = random.below(length);
          chars.splice(at, 1 + random.below(8));
        }
        break;
      case 1:
        chars.splice(random.below(length + 1), 0, ...random.pick(tokens));
        break;
      case 2:
        if (length > 0) {
          // 印字できる ASCII か、ひらがなと漢字の範囲の1字。
          const code = random.below(2) === 0 ? 0x20 + random.below(0x5f) : 0x3041 + random.below(0x6000);
          chars[random.below(length)] = String.fromCodePoint(code);
        }
        break;
      case 3:
        if (length > 0) {
          chars = chars.slice(0, random.below(length));
        }
        break;
      default:
        if (length > 0) {
          const at = random.below(length);
          chars.splice(at, 0, ...chars.slice(at, at + 1 + random.below(10)));
        }
    }
  }
  return chars.join("");
}
