// A generator whose last parameter takes the arguments that are left, called by its name and through a type that takes
// them one by one or together.

function* counted(first: number, ...others: number[]): Generator<number, string, void> {
  yield first;
  for (const other of others) {
    yield other * 2;
  }
  return `${others.length} others`;
}

type OneByOne = (first: number, second: number) => Generator<number, string, void>;
type Together = (...all: number[]) => Generator<number, string, void>;

function all(steps: Generator<number, string, void>): string {
  const given: number[] = [];
  let step = steps.next();
  while (step.done !== true) {
    given.push(step.value);
    step = steps.next();
  }
  return `${given.join(",")} ${step.value}`;
}

export function run(): string {
  const oneByOne: OneByOne = counted;
  const together: Together = (...values) => counted(values.length, ...values);
  const kept: { make: typeof counted } = { make: counted };
  return [
    all(counted(1)),
    all(counted(1, 2, 3)),
    all(counted(1, ...[4, 5])),
    all(oneByOne(6, 7)),
    all(together(8, 9)),
    all(kept.make(1, 2, 3, 4)),
  ].join("\n");
}
