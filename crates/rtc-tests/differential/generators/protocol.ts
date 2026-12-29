// What a generator does with `next`, `return` and `throw`, and the order of its code and of the one that asks.

const log: string[] = [];

function* told(): Generator<number, string, string> {
  try {
    const first = yield 1;
    log.push(`first ${first}`);
    const second = yield first.length;
    log.push(`second ${second}`);
    return `${first}${second}`;
  } finally {
    log.push("closed");
  }
}

function* caught(): Generator<string, void, undefined> {
  for (let turn = 0; turn < 3; turn += 1) {
    try {
      yield `turn ${turn}`;
    } catch (error) {
      yield `caught ${error instanceof Error ? error.message : "?"}`;
    }
  }
}

function* tree(depth: number): Generator<number, number, undefined> {
  if (depth === 0) {
    return 1;
  }
  yield depth;
  const left = yield* tree(depth - 1);
  const right = yield* tree(depth - 1);
  return left + right;
}

function* naturals(): Generator<number, void, undefined> {
  try {
    for (let n = 0;; n += 1) {
      yield n;
    }
  } finally {
    log.push("no more");
  }
}

async function* slowly(count: number): AsyncGenerator<number, void, undefined> {
  for (let i = 0; i < count; i += 1) {
    await null;
    yield i * i;
  }
}

function text(step: IteratorResult<unknown, unknown>): string {
  return `${step.value}/${step.done}`;
}

export async function run(): Promise<string> {
  const lines: string[] = [];
  const talk = told();
  lines.push([talk.next("lost"), talk.next("abc"), talk.next("d"), talk.next("e")].map(text).join());
  const closed = told();
  lines.push([closed.next(""), closed.return("early"), closed.next("x")].map(text).join(), log.splice(0).join());
  const errors = caught();
  lines.push([errors.next(), errors.throw(new Error("boom")), errors.next(), errors.next(), errors.next()].map(text).join());
  const walk = tree(3);
  const seen: string[] = [];
  let step = walk.next();
  while (step.done !== true) {
    seen.push(String(step.value));
    step = walk.next();
  }
  lines.push(seen.join(), String(step.value));
  for (const n of naturals()) {
    if (n > 3) {
      break;
    }
  }
  const [a, b] = naturals();
  lines.push(`${a}${b} ${log.splice(0).join()}`);
  lines.push(naturals().filter((n) => n % 3 === 0).map((n) => n * n).drop(1).take(4).toArray().join(), log.splice(0).join());
  const squares: number[] = [];
  for await (const square of slowly(5)) {
    squares.push(square);
  }
  lines.push(squares.join());
  return lines.join("\n");
}

console.log(await run());
