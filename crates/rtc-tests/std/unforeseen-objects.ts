// An object that a wider type let into a place whose type does not admit it: a field of data with the same kind of value
// is used where the object has it, and anything else throws and leaves the object as it was.
// @requests: 3
type A = { x: number };
type B = { y: string; z: number };
type Longer = { more: string; x: number };
type Texts = { x: string };

function text(from: string): string {
  return `${from} of the request`;
}

function attempt(name: string, action: () => unknown): string {
  try {
    return `${name} ${String(action())}`;
  } catch (error) {
    return `${name} ${error instanceof TypeError ? "TypeError" : "another error"}`;
  }
}

function put<T>(holder: { d: T }, value: T): void {
  holder.d = value;
}

/** A holder of an `A` with a `value` of another type inside. */
function holding<T>(value: T): { d: A } {
  const narrow: { d: A } = { d: { x: 1 } };
  const wide: { d: A | T } = narrow;
  wide.d = value;
  return narrow;
}

class Counter {
  d: A = { x: 1 };
  #x = 3;
  get total(): number {
    return this.d.x + this.#x;
  }
}

function fields(): string[] {
  const other: B = { y: text("y"), z: 1 };
  const words: Texts = { x: text("x") };
  const longer: Longer = { more: text("more"), x: 7 };
  const counter = new Counter();
  put<A | B>(counter, other);
  const destructured = () => {
    const { d: { x } } = holding(other);
    return x;
  };
  return [
    attempt("read", () => holding(other).d.x),
    attempt("write", () => holding(other).d.x = 5),
    attempt("add", () => holding(other).d.x += 5),
    attempt("increment", () => holding(other).d.x++),
    attempt("text", () => holding(words).d.x),
    attempt("text-write", () => holding(words).d.x = 5),
    attempt("same-kind", () => holding(longer).d.x),
    attempt("same-kind-write", () => holding(longer).d.x += 1),
    attempt("class", () => counter.total),
    attempt("destructured", destructured),
    attempt("spread", () => ({ ...holding(other).d }).x),
    attempt("json", () => JSON.stringify(holding(other))),
    `${other.y} ${other.z} ${words.x} ${longer.more} ${longer.x}`,
  ];
}

function containers(): string[] {
  const other: B = { y: text("y"), z: 1 };
  const list: A[] = [{ x: 1 }];
  const wideList: (A | B)[] = list;
  wideList.push(other);
  const map = new Map<string, A>();
  const wideMap: Map<string, A | B> = map;
  wideMap.set("k", other);
  const set = new Set<A>();
  const wideSet: Set<A | B> = set;
  wideSet.add(other);
  const pair: [A, number] = [{ x: 1 }, 2];
  const widePair: [A | B, number] = pair;
  widePair[0] = other;
  const sum = () => {
    let all = 0;
    for (const one of set) all += one.x;
    return all;
  };
  return [
    attempt("list", () => list[1]?.x),
    attempt("mapped", () => list.map((one) => one.x).length),
    attempt("map", () => map.get("k")?.x),
    attempt("set", sum),
    attempt("tuple", () => pair[0].x),
  ];
}

async function waits(): Promise<string[]> {
  const other: B = { y: text("y"), z: 1 };
  const read = (holder: { d: A }) => () => holder.d.x;
  const closure = read(holding(other));
  const promised: { d: Promise<A> } = { d: Promise.resolve({ x: 1 }) };
  const wide: { d: Promise<A | B> } = promised;
  wide.d = Promise.resolve(other);
  const settled = await promised.d;
  const holder = holding(other);
  await Promise.resolve();
  return [
    attempt("closure", closure),
    attempt("await", () => settled.x),
    attempt("across-await", () => holder.d.x),
  ];
}

export async function run(): Promise<string> {
  return [...fields(), ...containers(), ...await waits()].join("\n");
}
