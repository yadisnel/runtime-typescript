// Types that name a member that each object inherits.
interface Told {
  readonly name: string;
  toString(): string;
  toLocaleString(): string;
}

class Point {
  readonly name = "point";
}

function first(bytes: Readonly<Uint8Array>): number | undefined {
  return bytes[0];
}

export function run(): string {
  const array: Readonly<Uint8Array> = new Uint8Array([7, 8]);
  const literal: Told = { name: "literal" };
  const instance: Told = new Point();
  return `${array.length} ${first(array)} ${literal.name} ${instance.name}`;
}
