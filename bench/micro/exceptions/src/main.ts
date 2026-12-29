// 005 SC-002 and SC-003: a loop of 10^8 calls inside `try` against the same loop without it, and what it costs to throw
// an error and catch it one level up. It prints the milliseconds of each round.

const CALLS: i32 = 100_000_000;
const THROWS: i32 = 1_000_000;
const ROUNDS = 7;

function step(value: i32): i32 {
  if (value === -1) {
    throw new RangeError("below 0");
  }
  return (value ^ (value << 1)) & 0xffff;
}

function plain(): i32 {
  let value: i32 = 1;
  for (let i: i32 = 0; i < CALLS; i += 1) {
    value = step(value) ^ i;
  }
  return value;
}

function inside(): i32 {
  let value: i32 = 1;
  try {
    for (let i: i32 = 0; i < CALLS; i += 1) {
      value = step(value) ^ i;
    }
  } catch {
    return 0;
  }
  return value;
}

function thrown(): i32 {
  let caught: i32 = 0;
  for (let i: i32 = 0; i < THROWS; i += 1) {
    try {
      step(-1);
    } catch (error) {
      caught += error instanceof RangeError ? 1 : 0;
    }
  }
  return caught;
}

function timed(work: () => i32, expected: i32): number {
  const begin = Date.now();
  if (work() !== expected) {
    throw new Error("A round gave another value");
  }
  return Date.now() - begin;
}

const value = plain();
const times: { plain: number[]; inside: number[]; thrown: number[] } = { plain: [], inside: [], thrown: [] };
for (let round = 0; round < ROUNDS; round += 1) {
  times.plain.push(timed(plain, value));
  times.inside.push(timed(inside, value));
  times.thrown.push(timed(thrown, THROWS));
}
console.log(JSON.stringify(times));
