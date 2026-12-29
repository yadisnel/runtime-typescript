// divergence: JD-037
// A function without captures is one value.

const make = (): () => number => () => 1;

export function run(): string {
  return String(make() === make());
}

console.log(run());
