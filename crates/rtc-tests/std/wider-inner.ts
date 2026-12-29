// A `[[number, string], boolean]` seen as a `readonly [readonly [unknown, unknown], unknown]`
// through each place that a value goes by: it is the same one.
type Narrow = [[number, string], boolean];
type Wide = readonly [readonly [unknown, unknown], unknown];

function made(): Narrow {
  const value: Narrow = [[3, "c"], true];
  return value;
}
function text(w: Wide): string {
  return `${String(w[0][0])} ${String(w[0][1])} ${String(w[1])}`;
}
function there(value: Wide | null | undefined): Wide {
  if (value === null || value === undefined) {
    throw new Error("none");
  }
  return value;
}

interface Has {
  readonly held: Wide;
}
interface MayHave {
  readonly held?: Wide;
}
interface Gives {
  get(): Wide;
}
interface Takes {
  take(value: Narrow): Wide;
}
class Holder {
  readonly #value = made();
  get(): Narrow {
    return this.#value;
  }
}
class Taker {
  take(value: Wide): Wide {
    return value;
  }
}
abstract class Base {
  abstract get(): Wide;
}
class Own extends Base {
  get(): Narrow {
    return made();
  }
}
class Other extends Base {
  constructor(readonly value: Wide) {
    super();
  }
  get(): Wide {
    return this.value;
  }
}
class Box<T> {
  constructor(readonly held: T) {}
  get(): T {
    return this.held;
  }
}
class Once {
  #left = true;
  next(): IteratorResult<Narrow, undefined> {
    if (!this.#left) {
      return { done: true, value: undefined };
    }
    this.#left = false;
    return { done: false, value: made() };
  }
  [Symbol.iterator](): this {
    return this;
  }
}

const held = (from: Has): Wide => from.held;
const maybe = (from: MayHave): Wide => there(from.held);
const element = (from: readonly Wide[]): Wide => there(from[0]);
const place = (from: readonly [unknown, Wide]): Wide => from[1];
const mapped = (from: ReadonlyMap<string, Wide>): Wide => there(from.get("k"));
const result = (from: () => Wide): Wide => from();
const given = (from: Gives): Wide => from.get();
const taken = (from: Takes): Wide => from.take(made());
const boxed = (from: Box<Wide>): readonly Wide[] => [from.held, from.get()];
const some = (from: Wide | null): Wide => there(from);
function yielded(from: Iterable<Wide>): Wide {
  for (const value of from) {
    return value;
  }
  throw new Error("none");
}
function* generated(): Generator<Narrow, undefined> {
  yield made();
}
function entry(from: ReadonlyMap<string, Wide>): Wide {
  for (const [, value] of from) {
    return value;
  }
  throw new Error("none");
}
async function settled(from: Promise<Has>): Promise<string> {
  const { held } = await from;
  return text(held);
}

export async function run(): Promise<string> {
  const one = made();
  const plain: { held: Narrow } = { held: one };
  const optional: { held?: Narrow } = { held: one };
  const getter = {
    get held(): Narrow {
      return one;
    },
  };
  const pair: [number, Narrow] = [1, one];
  const map = new Map<string, Narrow>([["k", one]]);
  const inUnion: { held: Narrow | null } = { held: one };
  const stored: () => Narrow = () => one;
  const ways: readonly Wide[] = [
    one,
    held(plain),
    maybe(optional),
    held(getter),
    element([one]),
    place(pair),
    mapped(map),
    entry(map),
    result(() => one),
    result(stored),
    given(new Holder()),
    given(new Own()),
    given(new Other(one)),
    taken(new Taker()),
    ...boxed(new Box<Narrow>(one)),
    some(inUnion.held),
    yielded(new Once()),
    yielded(new Set<Narrow>([one])),
    yielded(generated()),
  ];
  const lines: string[] = [];
  for (const way of ways) {
    lines.push(text(way));
  }
  lines.push(await settled(Promise.resolve(plain)));
  lines.push(String(held(plain) === one));
  return lines.join("\n");
}
