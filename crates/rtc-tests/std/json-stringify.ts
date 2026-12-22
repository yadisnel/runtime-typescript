import { parse, stringify, stringify$3 } from "./rt:lang/json.ts";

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

function text(value: string | undefined): string {
  return value === undefined ? "undefined" : value;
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
  lines.push(text(stringify(person)), text(stringify([person.address, child.address])));
  const last: Node = { value: 3, children: [] };
  const list: Node = { value: 1, next: { value: 2, next: last, children: [last, last] }, children: [] };
  lines.push(text(stringify(list)));
  const shapes: Shape[] = [{ kind: "circle", radius: 1 }, "none", { kind: "square", side: 2 }, null];
  lines.push(text(stringify(shapes)));
  const nested: Nested = [1, [2, [3, []]], 4];
  lines.push(text(stringify(nested)));
  lines.push(text(stringify({ 2: "b", z: 1, 1: "a", "a b": 2, "é\"": 3 })));
}

function alone(lines: string[]): void {
  lines.push(text(stringify("a\tb")), text(stringify(1 / 3)), text(stringify(Infinity)), text(stringify(true)));
  lines.push(text(stringify(null)), text(stringify(undefined)), text(stringify(() => 1)), text(stringify([])));
  lines.push(text(stringify({})), text(stringify([undefined, () => 1, null])));
  const held: { a: number | undefined; f: () => number; b?: number; c: string | (() => string) } = {
    a: undefined,
    f: () => 1,
    c: "c",
  };
  lines.push(text(stringify(held)));
  held.c = () => "c";
  lines.push(text(stringify(held)));
  held.b = 4;
  lines.push(text(stringify(held)));
}

function objects(lines: string[]): void {
  const point = new Point(1, 2);
  const named = new Named(3, 4);
  lines.push(text(stringify(point)), text(stringify(named)), text(stringify([point, named])));
  named.extra = "more";
  lines.push(text(stringify<Point>(named)));
  const prices: Money[] = [new Money(5), new Discount(6)];
  lines.push(text(stringify(prices)), text(stringify({ price: prices[0], none: null })));
  lines.push(text(stringify(new Discount(7))));
  let calls = 0;
  const literal = {
    toJSON(key: string): number[] | undefined {
      calls += 1;
      return key === "gone" ? undefined : [calls, key.length];
    },
  };
  lines.push(text(stringify(literal)), text(stringify({ gone: literal, kept: literal })));
  lines.push(text(stringify([literal])), text(stringify({ toJSON: null, a: 1 })));
  // What a `toJSON` gives is not asked again for its own.
  lines.push(text(stringify(new Wrapped(new Wrapped(1)))), text(stringify(new Wrapped([new Wrapped("in")]))));
  lines.push(text(stringify(new Wrapped(undefined))), text(stringify([new Wrapped(undefined)])));
  let reads = 0;
  const counted = {
    first: 1,
    get second(): string {
      reads += 1;
      return `read ${reads}`;
    },
  };
  lines.push(text(stringify(counted)), text(stringify(counted)));
}

function unknowns(lines: string[]): void {
  const values: unknown[] = [
    1, "two", null, undefined, false, [1, 2], [true, "x"], { a: { b: [] } }, new Point(1, 2), new Money(3), () => 1,
  ];
  for (const value of values) {
    lines.push(text(stringify(value)));
  }
  lines.push(text(stringify(values)));
  const source = '{"b":[1,{"c":null}],"a":"\\u0000\\"","1":{},"":[[]],"many":{"k1":1,"k2":2,"k3":3,"k4":4,"k5":5}}';
  const read = parse(source);
  lines.push(text(stringify(read)));
  if (typeof read === "object" && read !== null && "a" in read && "b" in read) {
    read.a = undefined;
    read.b = new Money(1);
    lines.push(text(stringify(read)), text(stringify({ read })));
  }
}

function refused(value: unknown): string {
  try {
    return text(stringify(value));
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
    lines.push(text(stringify(cycle)));
  } catch (error) {
    lines.push(error instanceof TypeError ? error.name : "another error");
  }
  const shared: Address = { street: "same" };
  lines.push(refused([shared, shared, { shared }]));
}

function spaces(lines: string[]): void {
  const value = { a: [1, [], {}, [2]], b: { "c:,{": "[,\"\\", d: null }, e: [], f: {} };
  for (const space of [0, 1, 2.9, 12, -3, NaN, "", "\t", "--", "0123456789xyz"]) {
    lines.push(text(stringify$3(value, null, space)));
  }
  lines.push(text(stringify$3([], undefined, 2)), text(stringify$3("{", null, 2)));
  lines.push(text(stringify$3(undefined, null, 2)), text(stringify$3([[]], null, undefined)));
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
