// The methods that ask a function whether a value passes a test take the truth of what the function gives.
const numbers = [0, 1, 2, NaN, 3];
const words = ["", "a", "bc"];
const found: (string | null | undefined)[] = [null, "x", undefined, ""];

function anything(value: number): unknown {
  return value > 1 ? { value } : value === 1 ? "" : 0n;
}

function nothing(): void {}

class Bag {
  size = 0;

  grow(by: number): number {
    this.size += by;
    return this.size - 1;
  }
}

function lists(): string[] {
  return [
    numbers.filter((value) => value).join(),
    numbers.filter((value) => value - 1).join(),
    words.filter((word) => word).join(),
    words.filter((word) => word.length - 1).join("|"),
    found.filter((word) => word).join(),
    numbers.filter(anything).join(),
    `${numbers.filter(nothing).length} ${words.filter(() => null).length} ${words.filter(() => Symbol.iterator).length}`,
    `${numbers.find((value) => value)} ${numbers.findIndex((value) => value)} ${numbers.find(nothing)}`,
    `${numbers.findLast((value) => value - 3)} ${numbers.findLastIndex((value) => value - 3)}`,
    `${numbers.some((value) => value)} ${numbers.every((value) => value)} ${[1n, 0n].every((value) => value)}`,
    `${words.some((word) => word)} ${words.every((word) => word)} ${words.every(() => [])} ${words.some(nothing)}`,
  ];
}

function others(): string[] {
  const bag = new Bag();
  const pair: [number, string] = [0, "one"];
  const bytes = new Uint8Array([0, 1, 2]);
  const larges = new BigInt64Array([0n, 5n]);
  return [
    `${numbers.filter((value) => bag.grow(value === 1 ? 1 : 0)).join()} ${bag.size}`,
    `${pair.filter((value) => value).join()} ${pair.every((value) => value)} ${pair.some((value) => value)}`,
    `${bytes.filter((value) => value)} ${bytes.filter(nothing).length} ${bytes.every(nothing)}`,
    `${bytes.findLast((value) => value - 2)} ${bytes.findLastIndex((value) => value - 2)} ${bytes.findLast(nothing)}`,
    `${bytes.some((value) => value)} ${bytes.every((value) => value)} ${bytes.every(() => "yes")}`,
    `${larges.filter((value) => value)} ${larges.findLastIndex((value) => value - 5n)}`,
    `${numbers.values().filter((value) => value).toArray().join()} ${words.values().some((word) => word)}`,
    `${words.values().every((word) => word)} ${numbers.values().find((value) => value - 1)}`,
  ];
}

export function run(): string {
  return [...lists(), ...others()].join("\n");
}
