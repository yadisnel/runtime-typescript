// divergence: JD-075
// A constant of a module written with `as const` is in read-only memory.

const LIMITS = { most: 9, names: ["a", "b"] } as const;
const changing = { least: 1 };

export function run(): string {
  changing.least += 1;
  const local = { inner: 3 } as const;
  return [Object.isFrozen(LIMITS), Object.isFrozen(changing), Object.isFrozen(local), LIMITS.most].join();
}

console.log(run());
