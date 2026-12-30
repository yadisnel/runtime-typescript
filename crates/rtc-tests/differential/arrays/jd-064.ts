// divergence: JD-064
// The third argument of a callback is a list.

const pair: [number, number] = [1, 2];

export function run(): string {
  return pair.map((_, at, all) => `${at} ${(all as unknown) === pair}`).join();
}

console.log(run());
