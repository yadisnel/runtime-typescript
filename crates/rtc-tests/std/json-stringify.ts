interface Address {
  street: string;
  zip?: string;
  floor?: number | undefined;
}

interface Person {
  name: string;
  age: number;
  admin: boolean;
  address: Address;
  tags: string[];
  scores: [number, string, boolean];
  partner: Person | null;
  nick?: string;
}

interface Node {
  value: number;
  next?: Node;
  children: Node[];
}

class Point {
  #hidden = 7;
  x: number;
  y: number;
  constructor(x: number, y: number) {
    this.x = x;
    this.y = y;
  }
  get length(): number {
    return this.#hidden + this.x;
  }
  move(by: number): void {
    this.x += by;
  }
}

class Named extends Point {
  label = "a \"label\"";
  extra?: string;
}

class Money {
  amount: number;
  constructor(amount: number) {
    this.amount = amount;
  }
  toJSON(key: string): string {
    return `${this.amount} EUR at '${key}'`;
  }
}

class Discount extends Money {
  override toJSON(key: string): string {
    return `-${super.toJSON(key)}`;
  }
}

class Wrapped {
  held: unknown;
  constructor(held: unknown) {
    this.held = held;
  }
  toJSON(): unknown {
    return this.held;
  }
}

type Shape = { kind: "circle"; radius: number } | { kind: "square"; side: number } | string | null;

type Nested = (number | Nested)[];

/** The text that `make` gives. JavaScript gives `undefined` where rt throws (JD-048). */
function text(make: () => string | undefined): string {
  try {
    return make() ?? "undefined";
  } catch (error) {
    if (error instanceof TypeError && error.code === "ERR_JSON_NO_TEXT") {
      return "undefined";
    }
    throw error;
  }
}

function typed(lines: string[]): void {
  const child: Person = {
    name: "Zoë\n\u0001\ud800 \u{1f600}",
    age: 1.5,
    admin: false,
    address: { street: "", floor: undefined },
    tags: [],
    scores: [NaN, "\\", true],
    partner: null,
  };
  const person: Person = {
    name: "Ana",
    age: -0,
    admin: true,
    address: { street: "Main", zip: "0/1", floor: 2 },
    tags: ["a", "b"],
    scores: [1e21, "", false],
    partner: child,
    nick: "an",
  };
  lines.push(text(() => JSON.stringify(person)), text(() => JSON.stringify([person.address, child.address])));
  const last: Node = { value: 3, children: [] };
  const list: Node = { value: 1, next: { value: 2, next: last, children: [last, last] }, children: [] };
  lines.push(text(() => JSON.stringify(list)));
  const shapes: Shape[] = [{ kind: "circle", radius: 1 }, "none", { kind: "square", side: 2 }, null];
  lines.push(text(() => JSON.stringify(shapes)));
  const nested: Nested = [1, [2, [3, []]], 4];
  lines.push(text(() => JSON.stringify(nested)));
  lines.push(text(() => JSON.stringify({ 2: "b", z: 1, 1: "a", "a b": 2, "é\"": 3 })));
}

function alone(lines: string[]): void {
  lines.push(text(() => JSON.stringify("a\tb")), text(() => JSON.stringify(1 / 3)), text(() => JSON.stringify(Infinity)), text(() => JSON.stringify(true)));
  lines.push(text(() => JSON.stringify(null)), text(() => JSON.stringify(undefined)), text(() => JSON.stringify(() => 1)), text(() => JSON.stringify([])));
  lines.push(text(() => JSON.stringify({})), text(() => JSON.stringify([undefined, () => 1, null])));
  const held: { a: number | undefined; f: () => number; b?: number; c: string | (() => string) } = {
    a: undefined,
    f: () => 1,
    c: "c",
  };
  lines.push(text(() => JSON.stringify(held)));
  held.c = () => "c";
  lines.push(text(() => JSON.stringify(held)));
  held.b = 4;
  lines.push(text(() => JSON.stringify(held)));
}

function objects(lines: string[]): void {
  const point = new Point(1, 2);
  const named = new Named(3, 4);
  lines.push(text(() => JSON.stringify(point)), text(() => JSON.stringify(named)), text(() => JSON.stringify([point, named])));
  named.extra = "more";
  const seen: Point = named;
  lines.push(text(() => JSON.stringify(seen)));
  const prices: Money[] = [new Money(5), new Discount(6)];
  lines.push(text(() => JSON.stringify(prices)), text(() => JSON.stringify({ price: prices[0], none: null })));
  lines.push(text(() => JSON.stringify(new Discount(7))));
  let calls = 0;
  const literal = {
    toJSON(key: string): number[] | undefined {
      calls += 1;
      return key === "gone" ? undefined : [calls, key.length];
    },
  };
  lines.push(text(() => JSON.stringify(literal)), text(() => JSON.stringify({ gone: literal, kept: literal })));
  lines.push(text(() => JSON.stringify([literal])), text(() => JSON.stringify({ toJSON: null, a: 1 })));
  // What a `toJSON` gives is not asked again for its own.
  lines.push(text(() => JSON.stringify(new Wrapped(new Wrapped(1)))), text(() => JSON.stringify(new Wrapped([new Wrapped("in")]))));
  lines.push(text(() => JSON.stringify(new Wrapped(undefined))), text(() => JSON.stringify([new Wrapped(undefined)])));
  let reads = 0;
  const counted = {
    first: 1,
    get second(): string {
      reads += 1;
      return `read ${reads}`;
    },
  };
  lines.push(text(() => JSON.stringify(counted)), text(() => JSON.stringify(counted)));
}

function unknowns(lines: string[]): void {
  const values: unknown[] = [
    1, "two", null, undefined, false, [1, 2], [true, "x"], { a: { b: [] } }, new Point(1, 2), new Money(3), () => 1,
  ];
  for (const value of values) {
    lines.push(text(() => JSON.stringify(value)));
  }
  lines.push(text(() => JSON.stringify(values)));
  const source = '{"b":[1,{"c":null}],"a":"\\u0000\\"","1":{},"":[[]],"many":{"k1":1,"k2":2,"k3":3,"k4":4,"k5":5}}';
  const read = JSON.parse(source);
  lines.push(text(() => JSON.stringify(read)));
  if (typeof read === "object" && read !== null && "a" in read && "b" in read) {
    read.a = undefined;
    read.b = new Money(1);
    lines.push(text(() => JSON.stringify(read)), text(() => JSON.stringify({ read })));
  }
}

function refused(value: unknown): string {
  try {
    return text(() => JSON.stringify(value));
  } catch (error) {
    return error instanceof TypeError ? "TypeError" : "another error";
  }
}

function errors(lines: string[]): void {
  const cycle: Node = { value: 1, children: [] };
  cycle.next = cycle;
  const far: Node = { value: 1, children: [{ value: 2, children: [] }] };
  far.children.push({ value: 3, next: far, children: [] });
  const loop: unknown[] = [1];
  loop.push([loop]);
  const back: { self: unknown } = { self: null };
  back.self = new Wrapped(back);
  lines.push(refused(cycle), refused(far), refused(loop), refused(back), refused(1n), refused({ a: [2n] }));
  try {
    lines.push(text(() => JSON.stringify(cycle)));
  } catch (error) {
    lines.push(error instanceof TypeError ? error.name : "another error");
  }
  const shared: Address = { street: "same" };
  lines.push(refused([shared, shared, { shared }]));
}

function spaces(lines: string[]): void {
  const value = { a: [1, [], {}, [2]], b: { "c:,{": "[,\"\\", d: null }, e: [], f: {} };
  for (const space of [0, 1, 2.9, 12, -3, NaN, "", "\t", "--", "0123456789xyz"]) {
    lines.push(text(() => JSON.stringify(value, null, space)));
  }
  lines.push(text(() => JSON.stringify([], undefined, 2)), text(() => JSON.stringify("{", null, 2)));
  lines.push(text(() => JSON.stringify(undefined, null, 2)), text(() => JSON.stringify([[]], null, undefined)));
}

export function run(): string {
  const lines: string[] = [];
  typed(lines);
  alone(lines);
  objects(lines);
  unknowns(lines);
  errors(lines);
  spaces(lines);
  return lines.join("\n");
}
