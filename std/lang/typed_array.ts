// `TypedArray`, what the classes of `typed_arrays.ts` share (`contracts/language/api-typed-arrays.md`).
//
// The compiler reads and writes `xs[i]` with the fields `#bytes`, `#first`, `#count` and `#end`
// (`crates/rtc-lower/src/views.rs`). The length is read once, before the first call of a callback: a walk ends when the
// callback makes the buffer shorter.

import { toSorted } from "./array.ts";
import {
  ArrayBuffer,
  detached,
  MAX_INDEX,
  outOfRange,
  position,
  toIndex,
  View,
} from "./array_buffer.ts";
import { numberText } from "./intl.ts";
import { elementsLike, Iterator, type Sized } from "./iterator.ts";
import {
  type Handle,
  bigintFromString,
  bytesCopy,
  bytesLength,
  bytesLoad,
  bytesSort,
  bytesStore,
  elementAt,
  elementNumber,
  elementWidth,
  integer,
  isArrayValue,
  mathFloor,
  retyped,
  stringJoin,
  textOf,
  toNumber,
} from "./native.ts";

/** The shared part of the typed arrays. `Kind` is the number of a class and `T` the type of the value of an element. */
export abstract class TypedArray<Kind extends number, T extends number | bigint> extends View {
  readonly [index: number]: T;
  readonly #buffer: ArrayBuffer;
  readonly #bytes: Handle;
  /** The place of the first element in the bytes, in elements. */
  readonly #first: number;
  /** How many elements it has; `MAX_INDEX` when it has all those that fit up to the end of a resizable buffer. */
  readonly #count: number;
  /** Where its bytes end, or start in one that goes up to the end of a resizable buffer. */
  readonly #end: number;

  constructor(
    source?: number | ArrayBuffer | TypedArray<number, T> | readonly T[] | Iterable<T>,
    byteOffset?: number,
    length?: number,
  ) {
    super();
    const width = elementWidth<Kind>();
    if (source instanceof ArrayBuffer) {
      const start = byteOffset === undefined ? 0 : toIndex(byteOffset, "start offset");
      if (start % width !== 0) {
        throw outOfRange(`The start offset must be a multiple of ${width}`);
      }
      const count = length === undefined ? undefined : toIndex(length, "typed array length");
      if (source.detached) {
        throw detached();
      }
      const size = source.byteLength;
      if (start > size) {
        throw outOfRange(`Start offset ${start} is outside the bounds of the buffer`);
      }
      this.#buffer = source;
      this.#first = start / width;
      if (count === undefined && source.resizable) {
        this.#count = MAX_INDEX;
        this.#end = start;
      } else {
        if (count === undefined && size % width !== 0) {
          throw outOfRange(`The byte length must be a multiple of ${width}`);
        }
        this.#count = count ?? (size - start) / width;
        this.#end = start + this.#count * width;
        if (this.#end > size) {
          throw outOfRange(`Invalid typed array length: ${this.#count}`);
        }
      }
      this.#bytes = ArrayBuffer.bytesOf$(source);
      return;
    }
    const values = typeof source === "number" || source === undefined ? [] : elementsOf<T>(source);
    const held = values instanceof TypedArray ? values.checkedLength$() : values.length;
    const places = typeof source === "number" ? toIndex(source, "typed array length") : held;
    this.#buffer = new ArrayBuffer(places * width);
    this.#bytes = ArrayBuffer.bytesOf$(this.#buffer);
    this.#first = 0;
    this.#count = places;
    this.#end = places * width;
    this.#write(values, 0, held);
  }

  // The names with a `$` are not of JavaScript, so a class that extends this one has the others free.

  /** An array of the same class with `length` zeros. */
  protected abstract make$(length: number): this;
  /** An array of the same class with the elements of `source`, which has a length and is not iterable. */
  protected abstract like$(source: Sized): this;
  /** An array of the same class over `buffer`. */
  protected abstract view$(buffer: ArrayBuffer, byteOffset: number, length?: number): this;

  override width$(): number {
    return elementWidth<Kind>();
  }

  override over$(buffer: ArrayBuffer, byteOffset: number, byteLength: number): View {
    return this.view$(buffer, byteOffset, byteLength / elementWidth<Kind>());
  }

  get BYTES_PER_ELEMENT(): number {
    return elementWidth<Kind>();
  }

  override get buffer(): ArrayBuffer {
    return this.#buffer;
  }

  override get byteOffset(): number {
    return this.#isOutside() ? 0 : this.#first * elementWidth<Kind>();
  }

  override get byteLength(): number {
    return this.length * elementWidth<Kind>();
  }

  get length(): number {
    const size = bytesLength(this.#bytes);
    if (this.#end > size) {
      return 0;
    }
    if (this.#count !== MAX_INDEX) {
      return this.#count;
    }
    return mathFloor((size - this.#end) / elementWidth<Kind>());
  }

  #isOutside(): boolean {
    return this.#buffer.detached || this.#end > bytesLength(this.#bytes);
  }

  /** The length, once the bytes are known to be there. */
  checkedLength$(): number {
    if (this.#isOutside()) {
      throw detached();
    }
    return this.length;
  }

  /** The number of its class. */
  kind$(): number {
    return elementNumber<Kind>();
  }

  /** The element at `place`, a whole number below the length. */
  load$(place: number): T {
    return bytesLoad<Kind, T>(this.#bytes, this.#first + place);
  }

  #store(place: number, value: T): void {
    bytesStore<Kind, T>(this.#bytes, this.#first + place, value);
  }

  /** Copies `count` elements of `source` from `at` on. */
  #write(source: TypedArray<number, T> | readonly T[], at: number, count: number): void {
    if (source instanceof TypedArray) {
      const width = elementWidth<Kind>();
      if (source.kind$() === elementNumber<Kind>()) {
        const start = source.byteOffset;
        bytesCopy(this.#bytes, (this.#first + at) * width, source.#bytes, start, count * width);
        return;
      }
      if (source.#bytes === this.#bytes) {
        const read: T[] = [];
        for (let index = 0; index < count; index += 1) {
          read.push(source.load$(index));
        }
        this.#write(read, at, count);
        return;
      }
      for (let index = 0; index < count; index += 1) {
        this.#store(at + index, source.load$(index));
      }
      return;
    }
    let next = at;
    for (const value of source) {
      this.#store(next, value);
      next += 1;
    }
  }

  at(place: number): T | undefined {
    const length = this.checkedLength$();
    const whole = integer(place);
    const at = whole < 0 ? length + whole : whole;
    return at >= 0 && at < length ? this.load$(at) : undefined;
  }

  copyWithin(target: number, start: number, end?: number): this {
    const length = this.checkedLength$();
    const to = position(target, length);
    const from = position(start, length);
    const last = end === undefined ? length : position(end, length);
    const count = last - from < length - to ? last - from : length - to;
    if (count > 0) {
      const width = elementWidth<Kind>();
      const first = this.#first;
      bytesCopy(
        this.#bytes,
        (first + to) * width,
        this.#bytes,
        (first + from) * width,
        count * width,
      );
    }
    return this;
  }

  entries(): Iterator<[number, T]> {
    return new ElementEntries<T>(this);
  }

  every(predicate: (value: T, index: number, array: this) => unknown): boolean {
    const length = this.checkedLength$();
    for (let index = 0; index < length && index < this.length; index += 1) {
      if (!Boolean(predicate(this.load$(index), index, this))) {
        return false;
      }
    }
    return true;
  }

  fill(value: T, start?: number, end?: number): this {
    const length = this.checkedLength$();
    const last = end === undefined ? length : position(end, length);
    for (let index = start === undefined ? 0 : position(start, length); index < last; index += 1) {
      this.#store(index, value);
    }
    return this;
  }

  filter(predicate: (value: T, index: number, array: this) => unknown): this {
    const length = this.checkedLength$();
    const kept: T[] = [];
    for (let index = 0; index < length && index < this.length; index += 1) {
      const value = this.load$(index);
      if (Boolean(predicate(value, index, this))) {
        kept.push(value);
      }
    }
    const made = this.make$(kept.length);
    made.#write(kept, 0, kept.length);
    return made;
  }

  find(predicate: (value: T, index: number, array: this) => unknown): T | undefined {
    const length = this.checkedLength$();
    for (let index = 0; index < length && index < this.length; index += 1) {
      const value = this.load$(index);
      if (Boolean(predicate(value, index, this))) {
        return value;
      }
    }
    return undefined;
  }

  findIndex(predicate: (value: T, index: number, array: this) => unknown): number {
    const length = this.checkedLength$();
    for (let index = 0; index < length && index < this.length; index += 1) {
      if (Boolean(predicate(this.load$(index), index, this))) {
        return index;
      }
    }
    return -1;
  }

  findLast(predicate: (value: T, index: number, array: this) => unknown): T | undefined {
    for (let index = this.checkedLength$() - 1; index >= 0; index -= 1) {
      if (index >= this.length) {
        continue;
      }
      const value = this.load$(index);
      if (Boolean(predicate(value, index, this))) {
        return value;
      }
    }
    return undefined;
  }

  findLastIndex(predicate: (value: T, index: number, array: this) => unknown): number {
    for (let index = this.checkedLength$() - 1; index >= 0; index -= 1) {
      if (index < this.length && Boolean(predicate(this.load$(index), index, this))) {
        return index;
      }
    }
    return -1;
  }

  forEach(action: (value: T, index: number, array: this) => void): void {
    const length = this.checkedLength$();
    for (let index = 0; index < length && index < this.length; index += 1) {
      action(this.load$(index), index, this);
    }
  }

  includes(search: T, from?: number): boolean {
    const length = this.checkedLength$();
    const isNaN = search !== search;
    for (let index = from === undefined ? 0 : position(from, length); index < length; index += 1) {
      const value = this.load$(index);
      if (value === search || (isNaN && value !== value)) {
        return true;
      }
    }
    return false;
  }

  indexOf(search: T, from?: number): number {
    const length = this.checkedLength$();
    for (let index = from === undefined ? 0 : position(from, length); index < length; index += 1) {
      if (this.load$(index) === search) {
        return index;
      }
    }
    return -1;
  }

  join(separator?: string): string {
    const length = this.checkedLength$();
    const texts: string[] = [];
    for (let index = 0; index < length; index += 1) {
      texts.push(textOf(this.load$(index)));
    }
    return stringJoin(texts, separator ?? ",");
  }

  keys(): Iterator<number> {
    return new ElementKeys<T>(this);
  }

  /** `from` has no element when the call gives none: `undefined` is the place 0. */
  lastIndexOf(search: T, ...from: (number | undefined)[]): number {
    const length = this.checkedLength$();
    const start = from.length === 0 ? length - 1 : integer(from[0] ?? 0);
    const place = start < 0 ? length + start : start;
    for (let index = place < length ? place : length - 1; index >= 0; index -= 1) {
      if (this.load$(index) === search) {
        return index;
      }
    }
    return -1;
  }

  map(change: (value: T, index: number, array: this) => T): this {
    const length = this.checkedLength$();
    const made = this.make$(length);
    for (let index = 0; index < length && index < this.length; index += 1) {
      made.#store(index, change(this.load$(index), index, this));
    }
    return made;
  }

  reduce<U = T>(step: (last: U, value: T, index: number, array: this) => U, ...first: U[]): U {
    const length = this.checkedLength$();
    let index = 0;
    if (first.length === 0) {
      if (length === 0) {
        throw emptyReduce();
      }
      first.push(retyped<T, U>(this.load$(0)));
      index = 1;
    }
    let last = elementAt(first, 0);
    for (; index < length && index < this.length; index += 1) {
      last = step(last, this.load$(index), index, this);
    }
    return last;
  }

  reduceRight<U = T>(step: (last: U, value: T, index: number, array: this) => U, ...first: U[]): U {
    let index = this.checkedLength$() - 1;
    if (first.length === 0) {
      if (index < 0) {
        throw emptyReduce();
      }
      first.push(retyped<T, U>(this.load$(index)));
      index -= 1;
    }
    let last = elementAt(first, 0);
    for (; index >= 0; index -= 1) {
      if (index < this.length) {
        last = step(last, this.load$(index), index, this);
      }
    }
    return last;
  }

  reverse(): this {
    let high = this.checkedLength$() - 1;
    for (let low = 0; low < high; low += 1) {
      const value = this.load$(low);
      this.#store(low, this.load$(high));
      this.#store(high, value);
      high -= 1;
    }
    return this;
  }

  set(source: TypedArray<number, T> | readonly T[] | Sized, offset?: number): void {
    const at = offset === undefined ? 0 : integer(offset);
    if (at < 0) {
      throw outOfRange("offset is out of bounds");
    }
    const length = this.checkedLength$();
    const values = isWritten<T>(source) ? source : this.like$(source);
    const count = values instanceof TypedArray ? values.checkedLength$() : values.length;
    if (at + count > length) {
      throw outOfRange("offset is out of bounds");
    }
    this.#write(values, at, count);
  }

  slice(start?: number, end?: number): this {
    const length = this.checkedLength$();
    const first = start === undefined ? 0 : position(start, length);
    const last = end === undefined ? length : position(end, length);
    const count = last > first ? last - first : 0;
    const made = this.make$(count);
    const width = elementWidth<Kind>();
    bytesCopy(made.#bytes, 0, this.#bytes, (this.#first + first) * width, count * width);
    return made;
  }

  some(predicate: (value: T, index: number, array: this) => unknown): boolean {
    return this.findIndex(predicate) >= 0;
  }

  sort(compare?: (a: T, b: T) => number): this {
    const length = this.checkedLength$();
    if (compare === undefined) {
      const width = elementWidth<Kind>();
      const start = this.#first * width;
      bytesSort(this.#bytes, elementNumber<Kind>(), start, start + length * width);
      return this;
    }
    const values: T[] = [];
    for (let index = 0; index < length; index += 1) {
      values.push(this.load$(index));
    }
    const sorted = toSorted(values, compare);
    // The comparator can make the buffer shorter.
    const left = this.length;
    for (let index = 0; index < length && index < left; index += 1) {
      this.#store(index, sorted[index]!);
    }
    return this;
  }

  subarray(start?: number, end?: number): this {
    const length = this.length;
    const first = start === undefined ? 0 : position(start, length);
    const offset = (this.#first + first) * elementWidth<Kind>();
    if (end === undefined && this.#count === MAX_INDEX) {
      return this.view$(this.#buffer, offset);
    }
    const last = end === undefined ? length : position(end, length);
    return this.view$(this.#buffer, offset, last > first ? last - first : 0);
  }

  toReversed(): this {
    return this.slice().reverse();
  }

  toSorted(compare?: (a: T, b: T) => number): this {
    return this.slice().sort(compare);
  }

  toLocaleString(locales?: Intl.LocalesArgument, options?: Intl.NumberFormatOptions): string {
    const length = this.checkedLength$();
    const texts: string[] = [];
    for (let index = 0; index < length; index += 1) {
      texts.push(numberText(this.load$(index), locales, options));
    }
    return stringJoin(texts, ",");
  }

  toString(): string {
    return this.join();
  }

  values(): Iterator<T> {
    return new ElementValues<T>(this);
  }

  [Symbol.iterator](): Iterator<T> {
    return this.values();
  }

  // What a `for…of` goes over the elements with (`contracts/cursors.md`).
  protected first$(): number {
    return this.checkedLength$() > 0 ? 0 : -1;
  }

  protected after$(at: number): number {
    return at + 1 < this.checkedLength$() ? at + 1 : -1;
  }

  protected value$(at: number): T {
    return this.load$(at);
  }

  with(place: number, value: T): this {
    const length = this.checkedLength$();
    const whole = integer(place);
    const at = whole < 0 ? length + whole : whole;
    if (at < 0 || at >= length) {
      throw outOfRange("Invalid typed array index");
    }
    const made = this.slice();
    made.#store(at, value);
    return made;
  }
}

function emptyReduce(): TypeError {
  const error = new TypeError("Reduce of empty array with no initial value");
  error.code = "ERR_EMPTY_REDUCE";
  return error;
}

/** What `keys`, `values` and `entries` give: it reads each element when it gets there. */
abstract class ElementIterator<T extends number | bigint, U> extends Iterator<U> {
  /** The next place; -1 at the end. */
  #place = 0;
  readonly #list: TypedArray<number, T>;

  constructor(list: TypedArray<number, T>) {
    super();
    list.checkedLength$();
    this.#list = list;
  }

  /** What the iterator gives of the element `value` at `place`. */
  protected abstract read(value: T, place: number): U;

  override get [Symbol.toStringTag](): string {
    return "Array Iterator";
  }

  override next(): IteratorResult<U, undefined> {
    const place = this.#place;
    if (place < 0 || place >= this.#list.checkedLength$()) {
      this.#place = -1;
      return { value: undefined, done: true };
    }
    this.#place = place + 1;
    return { value: this.read(this.#list.load$(place), place), done: false };
  }
}

class ElementEntries<T extends number | bigint> extends ElementIterator<T, [number, T]> {
  protected override read(value: T, place: number): [number, T] {
    return [place, value];
  }
}

class ElementKeys<T extends number | bigint> extends ElementIterator<T, number> {
  protected override read(_: T, place: number): number {
    return place;
  }
}

class ElementValues<T extends number | bigint> extends ElementIterator<T, T> {
  protected override read(value: T): T {
    return value;
  }
}

function isList<T>(source: readonly T[] | Iterable<T>): source is readonly T[] {
  return isArrayValue(source);
}

function isTyped<T extends number | bigint>(
  source: TypedArray<number, T> | readonly T[] | Iterable<T>,
): source is TypedArray<number, T> {
  return source instanceof TypedArray;
}

/** Whether `source` is an array, typed or not, and not another object with a length. */
function isWritten<T extends number | bigint>(
  source: TypedArray<number, T> | readonly T[] | Sized,
): source is TypedArray<number, T> | readonly T[] {
  return source instanceof TypedArray || isArrayValue(source);
}

/** The elements of `source`, read now when an iterator gives them. */
function elementsOf<T extends number | bigint>(
  source: TypedArray<number, T> | readonly T[] | Iterable<T>,
): TypedArray<number, T> | readonly T[] {
  if (isTyped<T>(source) || isList<T>(source)) {
    return source;
  }
  return [...source];
}

/** What `from` of a class of typed arrays reads from `source`, each value changed by `map`. */
export function valuesFrom<U, T extends number | bigint>(
  source: Iterable<U>,
  map: ((value: U, index: number) => T) | undefined,
  convert: (value: U) => T,
): T[] {
  const values: T[] = [];
  let index = 0;
  // `map` can change what `source` holds: every value is read first.
  for (const value of [...source]) {
    values.push(map === undefined ? convert(value) : map(value, index));
    index += 1;
  }
  return values;
}

/** The same for a `source` that has a length and is not iterable. `convert` gets `undefined` for a place without a
 * value. */
export function valuesLike<U, T extends number | bigint>(
  source: Sized,
  map: ((value: U, index: number) => T) | undefined,
  convert: (value: U | undefined) => T,
): T[] {
  if (source instanceof TypedArray) {
    return valuesFrom<U, T>(retyped<Sized, Iterable<U>>(source), map, convert);
  }
  const values: T[] = [];
  let index = 0;
  for (const value of elementsLike<U>(source)) {
    if (map !== undefined) {
      values.push(map(retyped<U | undefined, U>(value), index));
    } else {
      values.push(convert(value));
    }
    index += 1;
  }
  return values;
}

/** `value` as an element of an array of numbers. */
export function numberElement<U>(value: U): number {
  if (typeof value === "bigint") {
    throw new TypeError("Cannot convert a BigInt value to a number");
  }
  return toNumber(value);
}

/** `value` as an element of an array of `bigint`: no number is one. */
export function bigintElement<U>(value: U): bigint {
  if (typeof value === "bigint") {
    return value;
  }
  if (typeof value === "boolean") {
    return value ? 1n : 0n;
  }
  if (
    typeof value === "number" || typeof value === "symbol" || value === undefined || value === null
  ) {
    throw new TypeError(`Cannot convert ${String(value)} to a BigInt`);
  }
  // A sum with a text asks an object for its primitive value.
  return bigintFromString("" + value);
}
