// A chain of `map` and `filter` with the callbacks written in place, against the loop that a person writes for
// the same list. It prints the milliseconds of each round.

const LENGTH = 1_000;
const TIMES = 100_000;
const ROUNDS = 7;

function chain(values: readonly number[]): number[] {
  return values
    .map((value) => value * 3 + 1)
    .filter((value) => value % 2 === 0)
    .map((value) => value / 2);
}

function loop(values: readonly number[]): number[] {
  const out: number[] = [];
  for (const value of values) {
    const next = value * 3 + 1;
    if (next % 2 === 0) {
      out.push(next / 2);
    }
  }
  return out;
}

function timed(
  work: (values: readonly number[]) => number[],
  values: number[],
  expected: number,
): number {
  const begin = Date.now();
  let sum = 0;
  for (let time = 0; time < TIMES; time += 1) {
    values[0] = time;
    const out = work(values);
    sum += out.length + (out[0] ?? 0);
  }
  if (sum !== expected) {
    throw new Error("A round gave another value");
  }
  return Date.now() - begin;
}

function sumOf(values: number[]): number {
  let sum = 0;
  for (let time = 0; time < TIMES; time += 1) {
    values[0] = time;
    const out = loop(values);
    sum += out.length + (out[0] ?? 0);
  }
  return sum;
}

const values = Array.from({ length: LENGTH }, (_, place) => place);
const expected = sumOf(values);
const times: { chain: number[]; loop: number[] } = { chain: [], loop: [] };
for (let round = 0; round < ROUNDS; round += 1) {
  times.chain.push(timed(chain, values, expected));
  times.loop.push(timed(loop, values, expected));
}
console.log(JSON.stringify(times));
