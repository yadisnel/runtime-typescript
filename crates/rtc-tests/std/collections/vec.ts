import { Vec } from "rt:collections";

function thrown(run: () => void): string {
  try {
    run();
    return "nothing";
  } catch (error) {
    return error instanceof RangeError ? `${error.code} ${error.message}` : "another error";
  }
}

function listOf<T>(items: readonly T[]): Vec<T> {
  const out = new Vec<T>();
  for (const item of items) {
    out.push(item);
  }
  return out;
}

function shown<T>(items: Vec<T>): string {
  const out: string[] = [];
  for (const item of items) {
    out.push(`${item}`);
  }
  return `${items.length}/${items.capacity}: ${out.join(" ")}`;
}

function changes(lines: string[]): void {
  const words = listOf(["b", "c", "d"]);
  words.insert(0, "a");
  words.insert(4, "e");
  words.insert(2, "x");
  lines.push(shown(words));
  lines.push(`${words.get(0)} ${words.get(6)} ${words.get(-1)} ${words.at(5)}`);
  words.set(2, "y");
  lines.push(`${words.remove(2)} ${words.swapRemove(0)} ${words.pop()}`);
  lines.push(shown(words));
  words.reverse();
  lines.push(`${shown(words)} ${words.contains("c")} ${words.indexOf("b")} ${words.indexOf("z")}`);
  words.reserve(7);
  words.extend(listOf(["m", "n"]));
  lines.push(shown(words));
  words.shrinkToFit();
  lines.push(shown(words));
  words.truncate(9);
  words.truncate(1);
  lines.push(shown(words));
  words.clear();
  lines.push(`${shown(words)} ${words.pop()}`);
  lines.push(thrown(() => words.at(0)));
}

export function run(): string {
  const lines: string[] = [];
  changes(lines);
  const numbers = Vec.withCapacity<number>(6);
  numbers.extend(listOf([1, 1, 2, NaN, NaN, 3, 1]));
  lines.push(`${numbers.contains(NaN)} ${numbers.indexOf(NaN)}`);
  numbers.dedup();
  lines.push(shown(numbers));
  numbers.retain((n) => n < 3);
  lines.push(shown(numbers));
  lines.push(shown(numbers.map((n, i) => `${n}@${i}`)));
  lines.push(shown(numbers.filter((n, i) => n === 1 && i > 0)));
  let total = 0;
  numbers.forEach((n) => {
    total += n;
  });
  lines.push(`${total} ${numbers.toArray().join("-")} ${shown(numbers.slice(1))} ${shown(numbers.slice(-3, 2))}`);
  lines.push(shown(numbers.slice(5, 1)));
  const holes = Vec.from(listOf<number | undefined>([undefined, 1, undefined]));
  lines.push(`${shown(holes)} ${holes.indexOf(undefined)} ${holes.pop()} ${holes.length}`);
  lines.push(thrown(() => numbers.set(3, 1)));
  lines.push(thrown(() => numbers.insert(4, 1)));
  lines.push(thrown(() => numbers.remove(-1)));
  lines.push(thrown(() => numbers.truncate(-1)));
  lines.push(thrown(() => numbers.reserve(-1)));
  return lines.join("\n");
}
