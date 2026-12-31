// `new` takes the class from any value: a property, an element, the result of a call or a choice of two.
class Shape {
  constructor(readonly name: string = "shape") {}
  shown(): string {
    return `<${this.name}>`;
  }
}

class Square extends Shape {
  constructor(name: string = "square") {
    super(`${name}!`);
  }
  override shown(): string {
    return `[${this.name}]`;
  }
}

class Bag {
  readonly held: string[];
  constructor(...held: string[]) {
    this.held = held;
  }
}

class Factory {
  static readonly kind: typeof Shape = Square;
  constructor(readonly kind: new (name: string) => Shape) {}
  make(name: string): Shape {
    return new this.kind(name);
  }
}

let calls = 0;

function chosen(): typeof Shape {
  calls += 1;
  return calls % 2 === 0 ? Square : Shape;
}

function counting(start: number): { Counter: new (step: number) => { next(): number } } {
  let at = start;
  class Counter {
    constructor(readonly step: number) {}
    next(): number {
      at += this.step;
      return at;
    }
  }
  return { Counter };
}

const kept: Shape[] = [];

function keep(table: { kind: typeof Shape }, name: string): void {
  kept.push(new table.kind(name));
}

export function run(): string {
  const table = { kind: Shape, inner: { kind: Square }, bag: Bag };
  const list = [Shape, Square];
  const named: Record<"shape" | "square", typeof Shape> = { shape: Shape, square: Square };
  const local = counting(10);
  const counter = new local.Counter(2);
  counter.next();
  keep(table, "k1");
  keep({ kind: Square }, "k2");
  const bags: { make: new (...held: string[]) => Bag } = { make: Bag };
  const flag = list.length > 1;
  return [
    new table.kind("a").shown(),
    new table.kind().shown(),
    new table.inner.kind("b").shown(),
    new list[1]!("c").shown(),
    new list[0]!().shown(),
    new named["square"]("d").shown(),
    new (chosen())("e").shown(),
    new (chosen())("f").shown(),
    new (flag ? Square : Shape)("g").shown(),
    new Factory.kind("h").shown(),
    new Factory(Square).make("i").shown(),
    new table.bag("x", "y", "z").held.join(""),
    new bags.make(...new table.bag("p", "q").held, "r").held.join(""),
    `${new table.bag().held.length}`,
    `${counter.next()} ${new local.Counter(5).next()}`,
    `${new table.inner.kind() instanceof Shape} ${calls}`,
    kept.map((shape) => shape.shown()).join(""),
  ].join(" ");
}
