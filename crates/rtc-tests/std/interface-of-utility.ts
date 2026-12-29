// An interface that extends a utility type has its properties, before its own.

interface Row {
  name: string;
  id: number;
  at?: number;
}

interface Sizes extends Record<"width" | "height", number> {
  depth: number;
}

interface Short extends Pick<Row, "name" | "id"> {
  more: string;
}

class Box implements Record<"right" | "left", number> {
  right = 1;
  left = 2;
}

function area(of: Sizes): number {
  return of.width * of.height * of.depth;
}

export function run(): string {
  const sizes: Sizes = { width: 2, height: 3, depth: 4 };
  const short: Short = { name: "n", id: 1, more: "m" };
  return `${area(sizes)} ${JSON.stringify(sizes)} ${JSON.stringify(short)} ${JSON.stringify(new Box())}`;
}
