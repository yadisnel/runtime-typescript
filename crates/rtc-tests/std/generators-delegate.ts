// `yield*` (009 FR-006): the caller talks to the inner iterator until it ends, and its last value is the one of the
// expression.
const lines: string[] = [];
const log: string[] = [];

function show(...values: unknown[]): void {
  lines.push(values.map((value) => (typeof value === "string" ? value : JSON.stringify(value))).join(" "));
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : "no error";
}

function nameOf(error: unknown): string {
  return error instanceof Error ? error.name : "no error";
}

export function run(): string {
  return lines.join("\n");
}

function* inner(name: string): Generator<string, number, string> {
  let asked = 0;
  try {
    while (asked < 3) {
      try {
        const sent = yield `${name} ${asked}`;
        log.push(`${name} got ${sent}`);
      } catch (error) {
        log.push(`${name} caught ${messageOf(error)}`);
      }
      asked += 1;
    }
    return asked;
  } finally {
    log.push(`${name} closed`);
  }
}

function* outer(): Generator<string, string, string> {
  const first = yield* inner("a");
  const second = yield* inner("b");
  return `${first} and ${second}`;
}

const whole = outer();
show(whole.next("lost").value, whole.next("x").value, whole.throw(new Error("y")).value);
show(whole.next("z").value, whole.return("stop"), whole.next("w"));
show(log.join("; "));

// Lists, texts and collections, which take no value and have no `throw`.
function* lists(): Generator<string | number, void, unknown> {
  yield* [1, 2];
  yield* "añ😀";
  yield* new Set([3, 4]);
  yield* [];
}
show([...lists()]);
function* overList(): Generator<number, string, unknown> {
  try {
    yield* [1, 2, 3];
  } catch (error) {
    return nameOf(error);
  }
  return "end";
}
const list = overList();
show(list.next().value, list.throw(new Error("lost")).value, list.next().done);
const ended = overList();
show(ended.next().value, ended.return("given"), ended.next());

// An iterator of the program, whose `return` and `throw` are called when it has them.
class Steps implements Iterable<number> {
  constructor(private readonly closes: boolean) {}

  [Symbol.iterator](): Iterator<number, string> {
    let at = 0;
    const next = (): IteratorResult<number, string> =>
      at < 3 ? { done: false, value: (at += 1) } : { done: true, value: "steps" };
    if (!this.closes) {
      return { next };
    }
    return {
      next,
      return(value?: string): IteratorResult<number, string> {
        log.push(`return ${value}`);
        return { done: true, value: `closed by ${value}` };
      },
    };
  }
}
function* overSteps(closes: boolean): Generator<number, string, unknown> {
  const steps: Iterable<number, string, unknown> = new Steps(closes);
  return `end of ${yield* steps}`;
}
log.length = 0;
for (const closes of [false, true]) {
  const run = overSteps(closes);
  show([run.next().value, run.next().value, run.next().value], run.next());
  const stopped = overSteps(closes);
  stopped.next();
  show(stopped.return("me"));
  const failed = overSteps(closes);
  failed.next();
  try {
    failed.throw(new RangeError("lost"));
  } catch (error) {
    show(nameOf(error), messageOf(error));
  }
}
show(log);

// An iterable that may be a list or an object.
function* all<T>(parts: Iterable<T>[]): Generator<T, number, undefined> {
  for (const part of parts) {
    yield* part;
  }
  return parts.length;
}
show([...all<number>([[1, 2], new Set([3]), new Steps(true)])]);

// It goes as deep as the calls do.
function* depth(n: number): Generator<number, number, undefined> {
  if (n === 0) return 0;
  yield n;
  return (yield* depth(n - 1)) + 1;
}
const deep = depth(50);
let sum = 0;
let step = deep.next();
for (; !step.done; step = deep.next()) sum += step.value;
show(sum, step.value);
