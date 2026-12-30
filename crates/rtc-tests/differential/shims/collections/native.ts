// The stand-in of the functions of the compiler for `rt:collections` (020 FR-003). The hashes are others than those of rt:
// no program can tell, since the order of the elements does not come from them.

interface Hashable {
  hash(hasher: unknown): void;
}

export function elementAt<T>(values: readonly T[], place: number): T {
  return values[place] as T;
}

export function putAt<T>(values: T[], value: T, place: number): void {
  values[place] = value;
}

export function lengthOf(values: readonly unknown[]): number {
  return values.length;
}

export function firstPlaces(values: unknown[], length: number): void {
  values.length = length;
}

export function listWith<T>(): T[] {
  return [];
}

export function retyped<T, U>(value: T): U {
  return value as unknown as U;
}

export function hashSecret(): number {
  return 1;
}

export function integerHash(value: number, secret: number): number {
  return Math.imul(Number(value) ^ secret, 0x9e3779b1) >>> 0;
}

export function hashJoin(before: number, part: number, secret: number): number {
  return Math.imul(before ^ part ^ secret, 0x85ebca6b) >>> 0;
}

export function wholeOf(value: number): number {
  return Math.trunc(value);
}

export function keyOf<K>(value: K): K {
  return value === 0 ? 0 as K : value;
}

function isObject(value: unknown): value is object {
  return typeof value === "object" && value !== null;
}

/** Whether objects like `value` are one key only when they are one object: those of a class without `hash`. */
function isByIdentity(value: object): boolean {
  const prototype = Object.getPrototypeOf(value);
  return !Array.isArray(value) && prototype !== null && prototype !== Object.prototype;
}

export function keyHash(key: unknown, own: (part: Hashable, secret: number) => number, secret: number): number {
  if (!isObject(key)) {
    return [...String(key)].reduce((hash, letter) => hashJoin(hash, letter.codePointAt(0) ?? 0, secret), 0);
  }
  if ("hash" in key && typeof key.hash === "function") {
    return own(key as Hashable, secret);
  }
  if (isByIdentity(key)) {
    return 0;
  }
  return Object.values(key).reduce((hash, part) => hashJoin(hash, keyHash(part, own, secret), secret), 0);
}

export function isSameKey(one: unknown, other: unknown, own: (one: Hashable, other: Hashable) => boolean): boolean {
  if (one === other || (one !== one && other !== other)) {
    return true;
  }
  if (!isObject(one) || !isObject(other)) {
    return false;
  }
  if ("hash" in one && typeof one.hash === "function") {
    return own(one as Hashable, other as Hashable);
  }
  const names = Object.keys(one);
  return !isByIdentity(one) && names.length === Object.keys(other).length &&
    names.every((name) => isSameKey(Reflect.get(one, name), Reflect.get(other, name), own));
}

export function naturalOrder(
  one: unknown,
  other: unknown,
  own: (one: unknown, other: unknown) => number,
  none: () => number,
): number {
  if (isObject(one)) {
    return "compareTo" in one ? own(one, other) : none();
  }
  const [first, second] = [one as number, other as number];
  if (first !== first || second !== second) {
    // `NaN` goes after the other numbers.
    return Number(first !== first) - Number(second !== second);
  }
  return first < second ? -1 : first > second ? 1 : 0;
}
