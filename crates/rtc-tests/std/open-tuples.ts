// @environment
// Tuples with optional elements or a rest element, made where they are asked for.
const lines: string[] = [];
function say(...parts: unknown[]): void {
  lines.push(parts.map((part) => String(part)).join(" "));
}

type Pair = [number, string?];
type Path = [string, ...number[]];

class Reader {
  read(pair: Pair): string {
    return `${pair[0]} ${pair[1] ?? "none"} ${pair.length}`;
  }
}

class Louder extends Reader {
  override read(pair: Pair): string {
    return super.read(pair).toUpperCase();
  }
}

const total = (path: Path): string => {
  const [name, ...rest] = path;
  return `${name} ${rest.reduce((sum, one) => sum + one, 0)}`;
};

const swapped = (pair: Pair): Pair => [pair[0] + 1, "made"];

const readers: Reader[] = [new Reader(), new Louder()];
for (const reader of readers) {
  say(reader.read([1]), reader.read([2, "two"]), reader.read(swapped([3])));
}
const kept: Pair[] = [[4], [5, "five"]];
say(kept.map((pair) => pair.length).join(), JSON.stringify(kept));
say(total(["a"]), total(["b", 1, 2, 3]));

export function run(): string {
  return lines.join("\n");
}
