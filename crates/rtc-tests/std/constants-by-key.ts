// A write by a key of a generic type may be of any property, so the objects of the program are not constants.
const FIRST = { b: 1, c: 2 } as const;
const SECOND = { b: 1, c: 2 } as const;
const LIST = [1, 2] as const;

function set<T, K extends keyof T>(object: T, key: K, value: T[K]): void {
  object[key] = value;
}

function put<K extends "b" | "c">(object: { b: number; c: number }, key: K): void {
  object[key] = 7;
}

export function run(): string {
  const first: { b: number } = FIRST;
  set(first, "b", 9);
  put(SECOND, "c");
  return `${JSON.stringify([FIRST, SECOND])} ${LIST.join()}`;
}
