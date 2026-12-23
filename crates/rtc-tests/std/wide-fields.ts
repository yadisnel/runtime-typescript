// A field that may hold an object, or else a function or a primitive, takes more room than one that only holds an
// object: a type with only some of the fields reads each object where it has them (008 FR-001).
const lines: string[] = [];

class Kept {
  z = 1;
}
interface Point {
  x: number;
}
interface Counted {
  n: number;
}

function show(...all: Counted[]): void {
  lines.push(all.map((one) => `${one.n}`).join(" "));
}

const text: { v: string; n: number } = { v: "x", n: 1 };
const wide: { v: object; n: number } = { v: () => 1, n: 2 };
const shown: { v: { toString(): string }; n: number } = { v: 5, n: 3 };
const made: { v: typeof Kept; n: number } = { v: Kept, n: 4 };
const maker: { v: new () => Point; n: number } = {
  v: class {
    x = 3;
  },
  n: 5,
};
const listed: { v: Iterable<number>; n: number } = { v: [7], n: 6 };
const sized: { v: { length: number }; n: number } = { v: "abc", n: 7 };
show(text, wide, shown, made, maker, listed, sized);

const Made = made.v;
const Maker = maker.v;
lines.push(text.v, typeof wide.v, shown.v.toString(), `${new Made().z}`, `${new Maker().x}`, `${sized.v.length}`);
for (const value of listed.v) {
  lines.push(`${value}`);
}

export function run(): string {
  return lines.join("\n");
}
