// divergence: JD-070
// The last step of `Iterator.from` has no value.

function* one(): Generator<number, number, undefined> {
  yield 1;
  return 2;
}

const source: Iterator<number, number> = { next: () => ({ value: 9, done: true }) };

export function run(): string {
  const steps = Iterator.from(source);
  return `${steps.next().value} ${one().next().value}`;
}

console.log(run());
