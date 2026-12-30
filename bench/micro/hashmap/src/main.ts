// 008 SC-002: `HashMap<string, i64>` against the map that `specialize.py` writes for those types alone. It prints the
// milliseconds of each round.
import { HashMap } from "rt:collections";
import { stringMap } from "./by_hand.ts";

const KEYS = 100_000;
const TIMES = 20;
const ROUNDS = 7;

const keys = Array.from({ length: KEYS }, (_, place) => `key-${place * 7919}`);

function generic(): i64 {
  const map = new HashMap<string, i64>();
  let sum: i64 = 0;
  for (let time = 0; time < TIMES; time += 1) {
    for (const key of keys) {
      map.set(key, map.getOr(key, 0) + 1);
    }
    for (const key of keys) {
      sum += map.get(key) ?? 0;
    }
  }
  return sum;
}

function byHand(): i64 {
  const map = stringMap();
  let sum: i64 = 0;
  for (let time = 0; time < TIMES; time += 1) {
    for (const key of keys) {
      map.set(key, map.getOr(key, 0) + 1);
    }
    for (const key of keys) {
      sum += map.get(key) ?? 0;
    }
  }
  return sum;
}

function timed(work: () => i64, expected: i64): number {
  const begin = Date.now();
  if (work() !== expected) {
    throw new Error("A round gave another value");
  }
  return Date.now() - begin;
}

const expected = generic();
const times: { generic: number[]; byHand: number[] } = { generic: [], byHand: [] };
for (let round = 0; round < ROUNDS; round += 1) {
  times.generic.push(timed(generic, expected));
  times.byHand.push(timed(byHand, expected));
}
console.log(JSON.stringify(times));
