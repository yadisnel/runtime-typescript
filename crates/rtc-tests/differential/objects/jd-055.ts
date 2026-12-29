// divergence: JD-055
// `in` with a function does not find `prototype`.

function named(): void {}

export function run(): string {
  const f: object = named;
  return `${"prototype" in f} ${"call" in f}`;
}

console.log(run());
