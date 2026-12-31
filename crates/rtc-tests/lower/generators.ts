// The body of a generator is a function that goes on up to its next `yield`; a `return` of the caller runs its `finally`,
// and `for await` waits for what an async one gives.
const steps: string[] = [];

function* count(to: number): Generator<number, string, number | undefined> {
  let step = 1;
  try {
    for (let n = 0; n < to; n += step) step = (yield n) ?? 1;
    return "all";
  } finally {
    steps.push("closed");
  }
}

function* both(): Generator<number, void, number> {
  steps.push(yield* count(3));
}

async function* later(): AsyncGenerator<string, void, unknown> {
  yield "a";
  yield Promise.resolve("b");
}

export async function run(): Promise<string> {
  const it = both();
  steps.push(`${it.next(0).value}`, `${it.next(2).value}`, `${it.next(1).done}`);
  for (const n of count(9)) {
    steps.push(`${n}`);
    break;
  }
  for await (const text of later()) steps.push(text);
  return steps.join(" ");
}
