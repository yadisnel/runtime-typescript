// divergence: JD-065
// A tuple given as a list is a copy.

const pair: [number, string] = [1, "a"];

function isPair(list: readonly unknown[]): boolean {
  return list === pair;
}

export function run(): string {
  return String(isPair(pair));
}

console.log(run());
