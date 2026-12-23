import { Vec } from "rt:collections";

/** The inputs that a quicksort finds hard: in order, backwards, equal, few values, saw teeth, mixed and a peak. */
function inputs(length: number): number[][] {
  let seed = 11;
  const next = (): number => {
    seed = (seed * 48271) % 2147483647;
    return seed;
  };
  const out: number[][] = [[], [], [], [], [], [], []];
  for (let i = 0; i < length; i += 1) {
    out[0]!.push(i);
    out[1]!.push(length - i);
    out[2]!.push(5);
    out[3]!.push(next() % 4);
    out[4]!.push(i % 17);
    out[5]!.push(next());
    out[6]!.push(i < length / 2 ? i : length - i);
  }
  return out;
}

function listOf<T>(items: readonly T[]): Vec<T> {
  const out = new Vec<T>();
  for (const item of items) {
    out.push(item);
  }
  return out;
}

function isSorted(items: Vec<number>): boolean {
  for (let at: i64 = 1; at < items.length; at += 1) {
    if (items.at(at - 1) > items.at(at)) {
      return false;
    }
  }
  return true;
}

function sum(items: Vec<number>): number {
  let total = 0;
  items.forEach((n) => {
    total += n;
  });
  return total;
}

function isStable(): boolean {
  const pairs = new Vec<readonly [number, number]>();
  for (let i = 0; i < 100; i += 1) {
    pairs.push([i % 3, i]);
  }
  pairs.sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0));
  let kept = true;
  for (let at: i64 = 1; at < pairs.length; at += 1) {
    const before = pairs.at(at - 1);
    const after = pairs.at(at);
    kept &&= before[0] < after[0] || (before[0] === after[0] && before[1] < after[1]);
  }
  return kept;
}

export function run(): string {
  const lines: string[] = [];
  for (const length of [0, 1, 2, 19, 20, 21, 50, 127, 128, 1000, 3000]) {
    let right = 0;
    for (const input of inputs(length)) {
      const stable = listOf(input);
      const unstable = listOf(input);
      const before = sum(stable);
      stable.sort();
      unstable.sortUnstable();
      if (isSorted(stable) && isSorted(unstable) && sum(stable) === before && sum(unstable) === before) {
        right += 1;
      }
    }
    lines.push(`${length} ${right}`);
  }
  lines.push(`stable ${isStable()}`);
  const words = listOf(["pear", "fig", "apple", "Fig", ""]);
  words.sort();
  lines.push(words.toArray().join(","));
  words.sort((a, b) => (a.length < b.length ? -1 : a.length > b.length ? 1 : 0));
  lines.push(words.toArray().join(","));
  const odd = listOf([NaN, 2, -1, NaN, 0]);
  odd.sortUnstable();
  lines.push(odd.toArray().join(","));
  const flags = listOf([true, false, true]);
  flags.sort();
  const large = listOf([3n, -5n, 1n]);
  large.sort();
  lines.push(`${flags.toArray().join(",")} ${large.toArray().join(",")}`);
  const steps = listOf([10, 20, 30, 40]);
  lines.push([10, 40, 5, 25, 50].map((n) => `${steps.binarySearch(n)}`).join(" "));
  return lines.join("\n");
}
