// divergence: JD-038
// A function has no source text.

const one = (): number => 1;

export function run(): string {
  return String(one);
}

console.log(run());
