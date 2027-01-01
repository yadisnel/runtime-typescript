// The members of `Array` (`contracts/language/api-array.md`). A function whose first parameter is `self` is a member of the
// arrays, and any other one a member of `Array`. The compiler makes each call of a member a call of its function. A
// name that ends in `$1` is the member called with one argument.
//
// The length is read once, before the first call of a callback. An array that a callback makes shorter has no holes to
// visit, so the walk ends with it.

import { digitsText, numberText } from "./intl.ts";
import {
  elementsLike,
  type Iterator,
  ListEntries,
  ListKeys,
  ListValues,
  type Sized,
} from "./iterator.ts";
import {
  elementAt,
  flatInto,
  integer,
  isArrayValue,
  localTextOf,
  retyped,
  stringJoin,
  textOf,
  toNumber,
  told,
  valuesOf,
} from "./native.ts";

/** The position that `index` names in a list of `length` elements, a negative one counted from the end. */
function position(index: number, length: number): number {
  const whole = integer(index);
  if (whole < 0) {
    return length + whole > 0 ? length + whole : 0;
  }
  return whole < length ? whole : length;
}

export function isArray<Self>(value: Self): boolean {
  return isArrayValue(value);
}

export function of<T>(...items: T[]): T[] {
  return items;
}

export function from<T, U>(items: Iterable<T>, change: (value: T, index: number) => U): U[] {
  const out: U[] = [];
  let index = 0;
  for (const item of items) {
    out.push(change(item, index));
    index += 1;
  }
  return out;
}

export function from$1<T>(items: Iterable<T>): T[] {
  const out: T[] = [];
  for (const item of items) {
    out.push(item);
  }
  return out;
}

/** What `Array.from` gives of something whose type has only a length. */
export function fromLength<T, U>(
  items: Sized,
  change: (value: T | undefined, index: number) => U,
): U[] {
  const out: U[] = [];
  let index = 0;
  for (const value of elementsLike<T>(items)) {
    out.push(change(value, index));
    index += 1;
  }
  return out;
}

export function fromLength$1<T>(items: Sized): T[] {
  const out: T[] = [];
  for (const value of elementsLike<T>(items)) {
    out.push(retyped<T | undefined, T>(value));
  }
  return out;
}

/** `new Array(…)` of its elements: one that has only a length does not compile (JD-007). */
function made<Made>(...items: Made[]): Made[] {
  return items;
}
export { made as new };

/** `new Array(length).fill(value)`. */
export function filled<Made>(length: number, value: Made): Made[] {
  if (!(length >= 0 && length < 2 ** 32 && integer(length) === length)) {
    throw new RangeError("Invalid array length");
  }
  const out: Made[] = [];
  for (let index = 0; index < length; index += 1) {
    out.push(value);
  }
  return out;
}

export function at<T>(self: readonly T[], place: number): T | undefined {
  const whole = integer(place);
  return self[whole < 0 ? self.length + whole : whole];
}

export function concat<T>(self: readonly T[], ...items: (T | readonly T[])[]): T[] {
  const made: T[] = [];
  for (const value of self) {
    made.push(value);
  }
  for (const item of items) {
    flatInto(made, item, 1);
  }
  return made;
}

export function copyWithin<T>(self: T[], target: number, start: number, end?: number): T[] {
  const length = self.length;
  let to = position(target, length);
  let from = position(start, length);
  const last = end === undefined ? length : position(end, length);
  let count = last - from < length - to ? last - from : length - to;
  // Parts that overlap are copied from the end, so no element is written before it is read.
  const step = from < to && to < from + count ? -1 : 1;
  if (step < 0) {
    from += count - 1;
    to += count - 1;
  }
  while (count > 0) {
    self[to] = elementAt(self, from);
    from += step;
    to += step;
    count -= 1;
  }
  return self;
}

export function entries<T>(self: readonly T[]): Iterator<[number, T]> {
  return new ListEntries<T>(self);
}

export function every<T>(
  self: readonly T[],
  predicate: (value: T, index: number, array: readonly T[]) => boolean,
): boolean {
  const length = self.length;
  for (let index = 0; index < length && index < self.length; index += 1) {
    if (!predicate(elementAt(self, index), index, self)) {
      return false;
    }
  }
  return true;
}

export function fill<T>(self: T[], value: T, start?: number, end?: number): T[] {
  const length = self.length;
  const last = end === undefined ? length : position(end, length);
  for (let index = start === undefined ? 0 : position(start, length); index < last; index += 1) {
    self[index] = value;
  }
  return self;
}

export function filter<T, S = T>(
  self: readonly T[],
  predicate: (value: T, index: number, array: readonly T[]) => boolean,
): S[] {
  const kept: S[] = [];
  const length = self.length;
  for (let index = 0; index < length && index < self.length; index += 1) {
    const value = elementAt(self, index);
    if (predicate(value, index, self)) {
      kept.push(told<T, S>(value));
    }
  }
  return kept;
}

export function find<T, S = T>(
  self: readonly T[],
  predicate: (value: T, index: number, array: readonly T[]) => boolean,
): S | undefined {
  const length = self.length;
  for (let index = 0; index < length && index < self.length; index += 1) {
    const value = elementAt(self, index);
    if (predicate(value, index, self)) {
      return told<T, S>(value);
    }
  }
  return undefined;
}

export function findIndex<T>(
  self: readonly T[],
  predicate: (value: T, index: number, array: readonly T[]) => boolean,
): number {
  const length = self.length;
  for (let index = 0; index < length && index < self.length; index += 1) {
    if (predicate(elementAt(self, index), index, self)) {
      return index;
    }
  }
  return -1;
}

export function findLast<T, S = T>(
  self: readonly T[],
  predicate: (value: T, index: number, array: readonly T[]) => boolean,
): S | undefined {
  for (let index = self.length - 1; index >= 0; index -= 1) {
    if (index < self.length) {
      const value = elementAt(self, index);
      if (predicate(value, index, self)) {
        return told<T, S>(value);
      }
    }
  }
  return undefined;
}

export function findLastIndex<T>(
  self: readonly T[],
  predicate: (value: T, index: number, array: readonly T[]) => boolean,
): number {
  for (let index = self.length - 1; index >= 0; index -= 1) {
    if (index < self.length && predicate(elementAt(self, index), index, self)) {
      return index;
    }
  }
  return -1;
}

export function flat<T, Made>(self: readonly T[], depth?: number): Made[] {
  const made: Made[] = [];
  flatInto(made, self, depth === undefined ? 2 : integer(depth) + 1);
  return made;
}

export function flatMap<T, U>(
  self: readonly T[],
  callback: (value: T, index: number, array: readonly T[]) => U | readonly U[],
): U[] {
  const made: U[] = [];
  const length = self.length;
  for (let index = 0; index < length && index < self.length; index += 1) {
    flatInto(made, callback(elementAt(self, index), index, self), 1);
  }
  return made;
}

export function forEach<T>(
  self: readonly T[],
  callback: (value: T, index: number, array: readonly T[]) => void,
): void {
  const length = self.length;
  for (let index = 0; index < length && index < self.length; index += 1) {
    callback(elementAt(self, index), index, self);
  }
}

export function includes<T>(self: readonly T[], value: T, from?: number): boolean {
  const length = self.length;
  for (let index = from === undefined ? 0 : position(from, length); index < length; index += 1) {
    const found = elementAt(self, index);
    // A NaN, the only value that is not equal to itself, is found too.
    if (found === value || (found !== found && value !== value)) {
      return true;
    }
  }
  return false;
}

export function indexOf<T>(self: readonly T[], value: T, from?: number): number {
  const length = self.length;
  for (let index = from === undefined ? 0 : position(from, length); index < length; index += 1) {
    if (elementAt(self, index) === value) {
      return index;
    }
  }
  return -1;
}

export function join<T>(self: readonly T[], separator?: string): string {
  const parts: string[] = [];
  for (const value of self) {
    parts.push(value === undefined || value === null ? "" : textOf(value));
  }
  return stringJoin(parts, separator === undefined ? "," : separator);
}

export function keys<T>(self: readonly T[]): Iterator<number> {
  return new ListKeys<T>(self);
}

export function lastIndexOf$1<T>(self: readonly T[], value: T): number {
  return lastIndexOf(self, value, self.length - 1);
}

/** `undefined` is the place 0. */
export function lastIndexOf<T>(self: readonly T[], value: T, from: number | undefined): number {
  const length = self.length;
  const start = integer(from ?? 0);
  for (
    let index = start < 0 ? length + start : start < length ? start : length - 1;
    index >= 0;
    index -= 1
  ) {
    if (elementAt(self, index) === value) {
      return index;
    }
  }
  return -1;
}

export function map<T, U>(
  self: readonly T[],
  callback: (value: T, index: number, array: readonly T[]) => U,
): U[] {
  const made: U[] = [];
  const length = self.length;
  for (let index = 0; index < length && index < self.length; index += 1) {
    made.push(callback(elementAt(self, index), index, self));
  }
  return made;
}

export function pop<T>(self: T[]): T | undefined {
  const last = self.length - 1;
  if (last < 0) {
    return undefined;
  }
  const value = elementAt(self, last);
  self.length = last;
  return value;
}

function emptyReduce(): TypeError {
  const error = new TypeError("Reduce of empty array with no initial value");
  error.code = "ERR_EMPTY_REDUCE";
  return error;
}

export function reduce<T, U = T>(
  self: readonly T[],
  callback: (accumulated: U, value: T, index: number, array: readonly T[]) => U,
  initial: U,
): U {
  let accumulated = initial;
  const length = self.length;
  for (let index = 0; index < length && index < self.length; index += 1) {
    accumulated = callback(accumulated, elementAt(self, index), index, self);
  }
  return accumulated;
}

export function reduce$1<T>(
  self: readonly T[],
  callback: (accumulated: T, value: T, index: number, array: readonly T[]) => T,
): T {
  const length = self.length;
  if (length === 0) {
    throw emptyReduce();
  }
  let accumulated = elementAt(self, 0);
  for (let index = 1; index < length && index < self.length; index += 1) {
    accumulated = callback(accumulated, elementAt(self, index), index, self);
  }
  return accumulated;
}

export function reduceRight<T, U = T>(
  self: readonly T[],
  callback: (accumulated: U, value: T, index: number, array: readonly T[]) => U,
  initial: U,
): U {
  let accumulated = initial;
  for (let index = self.length - 1; index >= 0; index -= 1) {
    if (index < self.length) {
      accumulated = callback(accumulated, elementAt(self, index), index, self);
    }
  }
  return accumulated;
}

export function reduceRight$1<T>(
  self: readonly T[],
  callback: (accumulated: T, value: T, index: number, array: readonly T[]) => T,
): T {
  const length = self.length;
  if (length === 0) {
    throw emptyReduce();
  }
  let accumulated = elementAt(self, length - 1);
  for (let index = length - 2; index >= 0; index -= 1) {
    if (index < self.length) {
      accumulated = callback(accumulated, elementAt(self, index), index, self);
    }
  }
  return accumulated;
}

export function reverse<T>(self: T[]): T[] {
  let high = self.length - 1;
  for (let low = 0; low < high; low += 1) {
    const value = elementAt(self, low);
    self[low] = elementAt(self, high);
    self[high] = value;
    high -= 1;
  }
  return self;
}

export function shift<T>(self: T[]): T | undefined {
  const length = self.length;
  if (length === 0) {
    return undefined;
  }
  const first = elementAt(self, 0);
  for (let index = 1; index < length; index += 1) {
    self[index - 1] = elementAt(self, index);
  }
  self.length = length - 1;
  return first;
}

export function slice<T>(self: readonly T[], start?: number, end?: number): T[] {
  const length = self.length;
  const last = end === undefined ? length : position(end, length);
  const copied: T[] = [];
  for (let index = start === undefined ? 0 : position(start, length); index < last; index += 1) {
    copied.push(elementAt(self, index));
  }
  return copied;
}

export function some<T>(
  self: readonly T[],
  predicate: (value: T, index: number, array: readonly T[]) => boolean,
): boolean {
  const length = self.length;
  for (let index = 0; index < length && index < self.length; index += 1) {
    if (predicate(elementAt(self, index), index, self)) {
      return true;
    }
  }
  return false;
}

/** How many elements `splice` takes from `start` on: `count`, up to those there are. */
function removed(count: number, start: number, length: number): number {
  const whole = integer(count);
  if (whole <= 0) {
    return 0;
  }
  return whole < length - start ? whole : length - start;
}

export function splice<T>(
  self: T[],
  start: number,
  removing: number | undefined,
  ...items: T[]
): T[] {
  const length = self.length;
  const from = position(start, length);
  const taken = removed(removing ?? 0, from, length);
  const out = slice(self, from, from + taken);
  const rest = slice(self, from + taken);
  self.length = from;
  for (const item of items) {
    self.push(item);
  }
  for (const item of rest) {
    self.push(item);
  }
  return out;
}

export function splice$1<T>(self: T[], start: number): T[] {
  return splice(self, start, self.length);
}

export function toReversed<T>(self: readonly T[]): T[] {
  return reverse(slice(self));
}

export function toSpliced<T>(
  self: readonly T[],
  start: number,
  removing: number | undefined,
  ...items: T[]
): T[] {
  const copied = slice(self);
  splice(copied, start, removing, ...items);
  return copied;
}

export function toSpliced$1<T>(self: readonly T[], start: number): T[] {
  return slice(self, 0, start);
}

export function unshift<T>(self: T[], ...items: T[]): number {
  splice(self, 0, 0, ...items);
  return self.length;
}

function replaced<T>(self: readonly T[], place: number, value: T): T[] {
  const whole = integer(place);
  const at = whole < 0 ? self.length + whole : whole;
  if (at < 0 || at >= self.length) {
    const error = new RangeError(`The array has no place ${place}`);
    error.code = "ERR_INDEX_RANGE";
    throw error;
  }
  const copied = slice(self);
  copied[at] = value;
  return copied;
}

export { replaced as with };

/**
 * Orders `values` with a merge sort, which is stable: runs of 1, 2, 4… elements are merged from one array to the other.
 * An `undefined` goes to the end and is never compared.
 */
function ordered<T>(values: readonly T[], compare: (a: T, b: T) => number): T[] {
  let from: T[] = [];
  const last: T[] = [];
  for (const value of values) {
    if (value === undefined) {
      last.push(value);
    } else {
      from.push(value);
    }
  }
  const length = from.length;
  for (let width = 1; width < length; width *= 2) {
    const to: T[] = [];
    for (let start = 0; start < length; start += 2 * width) {
      const middle = start + width < length ? start + width : length;
      const end = start + 2 * width < length ? start + 2 * width : length;
      let left = start;
      let right = middle;
      while (left < middle || right < end) {
        const isLeft =
          right >= end ||
          (left < middle && !(compare(elementAt(from, left), elementAt(from, right)) > 0));
        if (isLeft) {
          to.push(elementAt(from, left));
          left += 1;
        } else {
          to.push(elementAt(from, right));
          right += 1;
        }
      }
    }
    from = to;
  }
  for (const value of last) {
    from.push(value);
  }
  return from;
}

/** The same without a comparator: in the order of the texts of the values. */
function orderedByText<T>(values: readonly T[]): T[] {
  // Every value is read before the first `toString`, which may change the array.
  const held: T[] = [];
  const last: T[] = [];
  for (const value of values) {
    (value === undefined ? last : held).push(value);
  }
  const texts: string[] = [];
  const positions: number[] = [];
  for (const value of held) {
    positions.push(texts.length);
    texts.push(textOf(value));
  }
  const sorted = ordered(positions, (a, b) => {
    const left = elementAt(texts, a);
    const right = elementAt(texts, b);
    return left < right ? -1 : left > right ? 1 : 0;
  });
  const made: T[] = [];
  for (const position of sorted) {
    made.push(elementAt(held, position));
  }
  for (const value of last) {
    made.push(value);
  }
  return made;
}

/** Writes `values`, as many as `self` had, over its elements. */
function rewritten<T>(self: T[], values: readonly T[]): T[] {
  // A comparator that changes the array finds its elements written over, as in ECMAScript.
  let index = 0;
  for (const value of values) {
    self[index] = value;
    index += 1;
  }
  return self;
}

export function sort$0<T>(self: T[]): T[] {
  return rewritten(self, orderedByText(self));
}

export function sort<T>(self: T[], compare: ((a: T, b: T) => number) | undefined): T[] {
  return rewritten(self, toSorted(self, compare));
}

export function toSorted$0<T>(self: readonly T[]): T[] {
  return orderedByText(self);
}

type LocalOptions = Intl.NumberFormatOptions & Intl.DateTimeFormatOptions;

/** What a list inside another one may hold. */
type Inner = string | number | bigint | boolean | symbol | object | null | undefined;

function localText<T>(value: T, locales: Intl.LocalesArgument, options?: LocalOptions): string {
  // The value before `typeof` makes a `number` of it: an integer of 64 bits may have digits that a `number` does not.
  const held = value;
  if (value === undefined || value === null) {
    return "";
  }
  if (typeof value === "number") {
    const number = toNumber(value);
    const digits = textOf(held);
    return digits === textOf(number)
      ? numberText(number, locales, options)
      : digitsText(digits, locales, options);
  }
  if (typeof value === "bigint") {
    return numberText(value, locales, options);
  }
  if (isArrayValue(value)) {
    return toLocaleString(valuesOf<T, Inner>(value), locales, options);
  }
  return localTextOf(value, locales, options);
}

export function toLocaleString<T>(
  self: readonly T[],
  locales?: Intl.LocalesArgument,
  options?: LocalOptions,
): string {
  const texts: string[] = [];
  for (const value of self) {
    texts.push(localText(value, locales, options));
  }
  return stringJoin(texts, ",");
}

export function toString<T>(self: readonly T[]): string {
  return join(self);
}

export function toSorted<T>(
  self: readonly T[],
  compare: ((a: T, b: T) => number) | undefined,
): T[] {
  return compare === undefined ? orderedByText(self) : ordered(self, compare);
}

export function values<T>(self: readonly T[]): Iterator<T> {
  return new ListValues<T>(self);
}
