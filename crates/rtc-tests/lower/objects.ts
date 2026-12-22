// Objects are read through structural types: at one place when every shape of the type agrees, by the shape otherwise.
interface Named {
  name: string;
}

interface Point {
  x: number;
  y: number;
  label?: string;
  weight?: number;
}

interface Item {
  value: number;
  next: Item | null;
}

type Shape = { kind: "circle"; radius: number } | { kind: "square"; side: number };

function greet(thing: Named): string {
  return `hi ${thing.name}`;
}

function area(shape: Shape): number {
  if (shape.kind === "circle") {
    return 3 * shape.radius ** 2;
  }
  return shape.side * shape.side;
}

function describe(point: Point): string {
  return `${point.x},${point.y} ${point.label ?? "none"} ${point.weight ?? -1}`;
}

function sum(list: Item | null): number {
  let total = 0;
  for (let node = list; node !== null; node = node.next) {
    total += node.value;
  }
  return total;
}

interface Loose {
  a: number | string;
}

function loose(value: Loose): string {
  return typeof value.a === "number" ? `n${value.a}` : `s${value.a}`;
}

function same(a: Point, b: Point): boolean {
  return a === b;
}

export function run(): string {
  const user = { id: 7, name: "Ada" };
  const pet = { name: "Rex", legs: 4 };
  const point: Point = { x: 1, y: 2 };
  let out = `${greet(user)} ${greet(pet)} ${describe(point)}`;
  point.label = "p";
  point.weight = 0;
  point.x += 10;
  point.y++;
  const before = point.y--;
  out += `;${describe(point)} ${before}`;
  const spread: Point = { ...point, y: 9 };
  spread.label ??= "never";
  out += `;${describe(spread)} ${same(point, spread)} ${same(point, point)}`;
  const plain: Point = { x: 0, y: 0 };
  const bare: Point = { label: "z", ...plain, x: 5 };
  bare.weight ||= 3;
  bare.weight &&= 4;
  out += `;${describe(bare)} ${describe(plain)}`;
  out += `;${sum({ value: 1, next: { value: 2, next: { value: 3, next: null } } })}`;
  out += `;${area({ kind: "circle", radius: 2 })} ${area({ kind: "square", side: 3 })}`;
  const strict: { a: number } = { a: 4 };
  out += `;${loose(strict)} ${loose({ a: "b" })}`;
  const size = 3;
  const nested = { size, inner: { twice: (n: number) => n * 2 } };
  out += `;${nested.inner.twice(nested["size"])} ${typeof nested} ${nested ? "yes" : "no"}`;
  return out;
}
