/** `key in value` where `value` is an `Iterable` asks the list that it stands for. */
interface Counter<T> {
  next(): IteratorResult<T, undefined>;
}

function kind<T>(value: Counter<T> | Iterable<T>): string {
  return Symbol.iterator in value ? "iterable" : "counter";
}

function known<T extends object>(value: T, key: string): boolean {
  return key in value;
}

function sized(value: Iterable<number>): string {
  return `${"length" in value}${"0" in value}${"size" in value}`;
}

function thrown(value: Iterable<string>): string {
  try {
    return `${"length" in value}`;
  } catch (error) {
    return error instanceof TypeError ? "TypeError" : "?";
  }
}

export function run(): string {
  const end: Counter<number> = { next: () => ({ done: true, value: undefined }) };
  const pair: [number, number] = [1, 2];
  return [
    kind([1]),
    kind(pair),
    kind(new Set([1])),
    kind(new Map([[1, 2]])),
    kind([1].values()),
    kind(end),
    sized([1]),
    sized([]),
    sized(pair),
    sized(new Set([1])),
    thrown("ab"),
    thrown(["a"]),
    known([1], "0"),
    known({ a: 1 }, "a"),
    known({ a: 1 }, "b"),
  ].join();
}
