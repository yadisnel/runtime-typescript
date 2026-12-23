// Generators (009 FR-006): the body runs one step for each call of `next`, and `return` and `throw` go on from the
// `yield` where it stopped.
const lines: string[] = [];
const log: string[] = [];

function show(...values: unknown[]): void {
  lines.push(values.map((value) => (typeof value === "string" ? value : JSON.stringify(value))).join(" "));
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : "no error";
}

function described(error: unknown): string {
  return error instanceof Error ? `${error.name}: ${error.message}` : "no error";
}

export function run(): string {
  return lines.join("\n");
}

function* numbers(from: number, to: number): Generator<number, string, unknown> {
  log.push(`begin ${from}`);
  for (let n = from; n < to; n += 1) {
    yield n;
  }
  log.push("end");
  return `to ${to}`;
}

const first = numbers(1, 3);
show(log.length);
show(first.next(), first.next(), first.next(), first.next());
show(log.join(", "));

// The defaults and the patterns of the parameters run when the function is called.
let made = 0;
function* withDefault(size: number = (made += 1), { step }: { step: number } = { step: 2 }) {
  yield size * step;
}
const later = withDefault();
show(made, later.next().value, later.next().done);

function* throwsInParameter(value: number = failed("parameter")) {
  yield value;
}
function failed(what: string): never {
  throw new Error(what);
}
try {
  throwsInParameter();
} catch (error) {
  show("called:", messageOf(error));
}

// What `next` is given is the value of the `yield`; the one of the first call is lost.
function* conversation(): Generator<string, number, string> {
  let total = 0;
  const name = yield "name?";
  total += name.length;
  const city = yield `hello ${name}, city?`;
  total += city.length;
  return total;
}
const talk = conversation();
show(talk.next("lost").value, talk.next("Ana").value, talk.next("Vigo").value);

// `return` runs every `finally` on the way out, one of which may yield or return something else.
function* guarded(mode: string): Generator<string, string, unknown> {
  try {
    try {
      yield "one";
      yield "two";
    } finally {
      log.push("inner");
      if (mode === "yields") {
        yield "from finally";
      }
    }
  } finally {
    log.push("outer");
    if (mode === "returns") {
      return "another";
    }
  }
  return "end";
}
for (const mode of ["plain", "yields", "returns"]) {
  log.length = 0;
  const it = guarded(mode);
  show(mode, it.next(), it.return("given"), it.next(), it.next(), log.join());
}

// `throw` throws at the `yield`.
function* catches(): Generator<string, void, unknown> {
  while (true) {
    try {
      yield "waiting";
    } catch (error) {
      if (!(error instanceof RangeError)) {
        throw error;
      }
      yield `caught ${error.message}`;
    }
  }
}
const it = catches();
show(it.next().value, it.throw(new RangeError("one")).value, it.next().value);
try {
  it.throw(new TypeError("two"));
} catch (error) {
  show("out:", messageOf(error), it.next());
}

// One that has not begun does not run.
log.length = 0;
const unused = guarded("plain");
show(unused.return("early"), unused.next(), log.length);
const thrown = guarded("plain");
try {
  thrown.throw(new Error("early"));
} catch (error) {
  show(messageOf(error), thrown.next());
}

// One that is running cannot be asked again.
function* asksItself(): Generator<string, void, unknown> {
  try {
    own.next();
  } catch (error) {
    yield described(error);
  }
}
const own: Generator<string, void, unknown> = asksItself();
show(own.next().value);

// `for…of`, spreads and patterns.
function* fibonacci(): Generator<bigint, never, unknown> {
  let [a, b] = [0n, 1n];
  try {
    while (true) {
      yield a;
      [a, b] = [b, a + b];
    }
  } finally {
    log.push("closed");
  }
}
const some: bigint[] = [];
for (const n of fibonacci()) {
  if (n > 50n) break;
  some.push(n);
}
show(some.join(" "), log.join());
const [x, , y] = fibonacci();
show(String(x), String(y), [...numbers(5, 8)], Math.max(...numbers(1, 4)));
show([...new Map(pairs())], Array.from(numbers(0, 3), (n) => n * n));
function* pairs(): Generator<[string, number]> {
  yield ["a", 1];
  yield ["b", 2];
}
show([...fibonacci().take(5).map((n) => n * 2n)].join(), numbers(1, 5).reduce((a, b) => a + b));
show(String(numbers(1, 2)), numbers(1, 2)[Symbol.toStringTag]);

// Generators as methods, function expressions and closures.
class Tree<T> {
  constructor(readonly value: T, readonly children: Tree<T>[] = []) {}

  *[Symbol.iterator](): Generator<T, void, undefined> {
    yield this.value;
    for (const child of this.children) {
      yield* child;
    }
  }

  static *range(count: number): Generator<number> {
    for (let i = 0; i < count; i += 1) yield i;
  }
}
const tree = new Tree("root", [new Tree("a", [new Tree("a1"), new Tree("a2")]), new Tree("b")]);
show([...tree].join(" "), [...Tree.range(3)]);
let count = 0;
const counter = function* () {
  while (count < 3) {
    count += 1;
    yield () => count;
  }
};
show([...counter()].map((read) => read()));
const object = {
  *times(values: number[]) {
    for (const value of values) yield value * 3;
  },
};
show([...object.times([1, 2, 3])]);

// A `yield` inside an expression keeps what was worked out before it.
function* inside(): Generator<number, number, number> {
  const list = [1, yield 1, yield 2];
  return list[0]! + 10 * list[1]! + 100 * list[2]! + (yield 3) * 1000;
}
const inner = inside();
inner.next();
inner.next(2);
inner.next(3);
show(inner.next(4));
