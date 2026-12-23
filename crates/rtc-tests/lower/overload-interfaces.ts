// Methods with overloads and methods without them, each called through a type that has the other.
type Shown = string | number | boolean | undefined;
const lines: string[] = [];

function show(...values: Shown[]): void {
  lines.push(values.map((value) => `${value}`).join(" "));
}

interface Reader {
  read(count: number): string;
  read(name: string): string;
}
interface Counted {
  read(count: number): string;
}
interface Sized {
  read(name: string): number;
}

class Plain implements Reader {
  read(key: number | string): string {
    return `<${key}>`;
  }
}

class Both implements Counted, Sized {
  read(count: number): string;
  read(name: string): number;
  read(key: number | string): string | number {
    return typeof key === "number" ? `#${key}` : key.length;
  }
}

abstract class Base {
  abstract read(count: number): string;
  abstract read(name: string): string;
  twice(): string {
    return this.read(2) + this.read("two");
  }
}

class Made extends Base {
  override read(key: number | string): string {
    return `${key}${key}`;
  }
}

class Wide extends Plain {
  override read(count: number): string;
  override read(name: string): string;
  override read(name: string, times: number): string;
  override read(key: number | string, times?: number): string {
    return `${key}:${times ?? 0}`;
  }
}

function through(reader: Reader): string {
  return reader.read(1) + reader.read("a");
}

export function run(): string {
  const both = new Both();
  const counted: Counted = both;
  const sized: Sized = both;
  show(through(new Plain()), through(new Made()), through(new Wide()));
  show(counted.read(3).length, sized.read("four") + 1, new Made().twice());
  const plains: Plain[] = [new Plain(), new Wide()];
  show(plains.map((plain) => plain.read("p")).join());
  const read: (name: string) => number = (name) => both.read(name);
  show(read("three"), new Wide().read("w", 2));
  return lines.join(" | ");
}
