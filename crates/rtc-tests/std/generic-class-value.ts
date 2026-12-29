// @environment
// A generic class held as a value: its static members, what it is equal to and what it makes through a constructor type.
const lines: string[] = [];
function say(...parts: unknown[]): void {
  lines.push(parts.map((part) => String(part)).join(" "));
}

class Box<T> {
  static made = 0;
  readonly value: T;
  constructor(value: T) {
    this.value = value;
    Box.made += 1;
  }
  static of(value: number): Box<number> {
    return new Box(value);
  }
  static twice<U>(value: U): U[] {
    return [value, value];
  }
}

class Other {}

function read(box: typeof Box): string {
  return `${box.of(3).value} ${box.twice("a").join()} ${box.made}`;
}

const kept: typeof Box = Box;
say(read(Box), read(kept));
say(kept === Box, [Box, Other].length);

const make: new (value: string) => Box<string> = Box;
say(new make("typed").value, Box.made);

export function run(): string {
  return lines.join("\n");
}
