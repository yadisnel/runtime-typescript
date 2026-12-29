// A table made by a function that only the build runs.
// @absent: main.ts#sieve
function sieve(limit: number): number[] {
  const composite: boolean[] = [];
  const primes: number[] = [];
  for (let n = 0; n <= limit; n += 1) composite.push(false);
  for (let n = 2; n <= limit; n += 1) {
    if (composite[n]) continue;
    primes.push(n);
    for (let multiple = n * n; multiple <= limit; multiple += n) composite[multiple] = true;
  }
  return primes;
}

const LIMIT = 10_000;
const primes = comptime(() => sieve(LIMIT));

export function run(): string {
  return `${primes.length} ${primes[0]} ${primes[primes.length - 1]}`;
}
