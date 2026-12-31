// The lookups of `main.ts` in the `Map` of Node: the nanoseconds of one in each round.
const ROUNDS = 7;
const KEYS = 100_000;
const TURNS = 100;
const NANOSECONDS = 1_000_000;

const keys = Array.from({ length: KEYS }, (_, place) => `key-${place * 7919}`);
const map = new Map(keys.map((key) => [key, 1]));

function lookups() {
  let sum = 0;
  for (let turn = 0; turn < TURNS; turn += 1) {
    for (const key of keys) {
      sum += map.get(key) ?? 0;
    }
  }
  return sum;
}

const rounds = [];
while (rounds.length < ROUNDS) {
  const begin = performance.now();
  if (lookups() !== KEYS * TURNS) {
    throw new Error("A round gave another value");
  }
  rounds.push((performance.now() - begin) * NANOSECONDS / (KEYS * TURNS));
}
console.log(JSON.stringify({ map: rounds }));
