// `yield*`, `return` and `throw` of a generator with `finally`, and generators that never end.

const log: string[] = [];

function* inner(name: string): Generator<string, number, number> {
  try {
    const first = yield `${name}1`;
    const second = yield `${name}2 ${first}`;
    return first + second;
  } finally {
    log.push(`${name} ends`);
  }
}

function* outer(): Generator<string, string, number> {
  try {
    const sum = yield* inner("a");
    yield `sum ${sum}`;
    yield* inner("b");
    return "all";
  } catch (error) {
    yield error instanceof Error ? `caught ${error.message}` : "caught";
    return "after";
  } finally {
    log.push("outer ends");
  }
}

function* naturals(): Generator<number, void, void> {
  for (let at = 0; ; at += 1) {
    yield at;
  }
}

function* tree(depth: number): Generator<number, void, void> {
  if (depth > 0) {
    yield* tree(depth - 1);
    yield depth;
    yield* tree(depth - 1);
  }
}

function told(step: IteratorResult<string, string | number>): string {
  return JSON.stringify(step);
}

export function run(): string {
  const all = outer();
  log.push(told(all.next(0)), told(all.next(3)), told(all.next(4)), told(all.next(0)), told(all.next(1)), told(all.next(2)), told(all.next(5)));
  const thrown = outer();
  log.push(told(thrown.next(0)), told(thrown.throw(new Error("stop"))), told(thrown.next(0)), told(thrown.next(0)));
  const ended = outer();
  log.push(told(ended.next(0)), told(ended.return("early")), told(ended.next(0)));
  const unstarted = outer();
  log.push(told(unstarted.return("before")));
  const [zero, one, ...rest] = naturals().take(5);
  log.push(`${zero} ${one} ${rest.join()}`);
  log.push(naturals().filter((n) => n % 3 === 0).map((n) => n * n).drop(1).take(4).toArray().join());
  log.push([...tree(4)].join(""), `${naturals().find((n) => n > 10)} ${naturals().some((n) => n === 4)}`);
  return log.join("\n");
}

console.log(run());
