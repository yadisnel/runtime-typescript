// `TypedArray`, what the classes of `typed_arrays.ts` share (019 `contracts/api-typed-arrays.md`).
//
// The compiler reads and writes `xs[i]` with the fields `#bytes`, `#first`, `#count` and `#end`
// (`crates/rtc-lower/src/views.rs`). The length is read once, before the first call of a callback: a walk ends when the
// callback makes the buffer shorter.

import {
  bytesCopy,
  bytesLength,
  bytesLoad,
  bytesSort,
  bytesStore,
  elementAt,
  elementNumber,
  elementWidth,
  integer,
  mathFloor,
  retyped,
  stringJoin,
  textOf,
} from "./native.ts";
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

/** The shared part of the typed arrays. `Kind` is the number of a class and `T` the type of the value of an element. */
export abstract class TypedArray<Kind extends number, T extends number | bigint> extends View {
  readonly [index: number]: T;
  readonly #buffer: ArrayBuffer;
  readonly #bytes: object;
  /** The place of the first element in the bytes, in elements. */
  readonly #first: number;
  /** How many elements it has; `MAX_INDEX` when it has all those that fit up to the end of a resizable buffer. */
  readonly #count: number;
  /** Where its bytes end, or start in one that goes up to the end of a resizable buffer. */
  readonly #end: number;

  constructor(
    source?: number | ArrayBuffer | TypedArray<number, T> | readonly T[],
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
      this.#bytes = ArrayBuffer.bytesOf(source);
      return;
    }
    let count = 0;
    if (typeof source === "number") {
      count = toIndex(source, "typed array length");
    } else if (source !== undefined) {
      count = source instanceof TypedArray ? source.checkedLength() : source.length;
    }
    this.#buffer = new ArrayBuffer(count * width);
    this.#bytes = ArrayBuffer.bytesOf(this.#buffer);
    this.#first = 0;
    this.#count = count;
    this.#end = count * width;
    if (typeof source !== "number" && source !== undefined) {
      this.#write(source, 0, count);
    }
  }

  /** An array of the same class with `length` zeros. */
  protected abstract make(length: number): this;
  /** An array of the same class over `buffer`. */
  protected abstract view(buffer: ArrayBuffer, byteOffset: number, length?: number): this;

  get BYTES_PER_ELEMENT(): number {
    return elementWidth<Kind>();
  }

  get buffer(): ArrayBuffer {
    return this.#buffer;
  }

  get byteOffset(): number {
    return this.#isOutside() ? 0 : this.#first * elementWidth<Kind>();
  }

  get byteLength(): number {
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
  checkedLength(): number {
    if (this.#isOutside()) {
      throw detached();
    }
    return this.length;
  }

  /** The number of its class. */
  kind(): number {
    return elementNumber<Kind>();
  }

  /** The element at `place`, a whole number below the length. */
  load(place: number): T {
    return bytesLoad<Kind, T>(this.#bytes, this.#first + place);
  }

  #store(place: number, value: T): void {
    bytesStore<Kind, T>(this.#bytes, this.#first + place, value);
  }

  /** Copies `count` elements of `source` from `at` on. */
  #write(source: TypedArray<number, T> | readonly T[], at: number, count: number): void {
    if (source instanceof TypedArray) {
      const width = elementWidth<Kind>();
      if (source.kind() === elementNumber<Kind>()) {
        const start = source.byteOffset;
        bytesCopy(this.#bytes, (this.#first + at) * width, source.#bytes, start, count * width);
        return;
      }
      if (source.#bytes === this.#bytes) {
        const read: T[] = [];
        for (let index = 0; index < count; index += 1) {
          read.push(source.load(index));
        }
        this.#write(read, at, count);
        return;
      }
      for (let index = 0; index < count; index += 1) {
        this.#store(at + index, source.load(index));
      }
      return;
    }
    let index = at;
    for (const value of source) {
      this.#store(index, value);
      index += 1;
    }
  }

  at(index: number): T | undefined {
    const length = this.checkedLength();
    const whole = integer(index);
    const place = whole < 0 ? length + whole : whole;
    return place >= 0 && place < length ? this.load(place) : undefined;
  }

  copyWithin(target: number, start: number, end?: number): this {
    const length = this.checkedLength();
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

  every(predicate: (value: T, index: number, array: this) => boolean): boolean {
    const length = this.checkedLength();
    for (let index = 0; index < length && index < this.length; index += 1) {
      if (!predicate(this.load(index), index, this)) {
        return false;
      }
    }
    return true;
  }

  fill(value: T, start?: number, end?: number): this {
    const length = this.checkedLength();
    const last = end === undefined ? length : position(end, length);
    for (let index = start === undefined ? 0 : position(start, length); index < last; index += 1) {
      this.#store(index, value);
    }
    return this;
  }

  filter(predicate: (value: T, index: number, array: this) => boolean): this {
    const length = this.checkedLength();
    const kept: T[] = [];
    for (let index = 0; index < length && index < this.length; index += 1) {
      const value = this.load(index);
      if (predicate(value, index, this)) {
        kept.push(value);
      }
    }
    const made = this.make(kept.length);
    made.#write(kept, 0, kept.length);
    return made;
  }

  find(predicate: (value: T, index: number, array: this) => boolean): T | undefined {
    const place = this.findIndex(predicate);
    return place < 0 ? undefined : this.load(place);
  }

  findIndex(predicate: (value: T, index: number, array: this) => boolean): number {
    const length = this.checkedLength();
    for (let index = 0; index < length && index < this.length; index += 1) {
      if (predicate(this.load(index), index, this)) {
        return index;
      }
    }
    return -1;
  }

  findLast(predicate: (value: T, index: number, array: this) => boolean): T | undefined {
    const place = this.findLastIndex(predicate);
    return place < 0 ? undefined : this.load(place);
  }

  findLastIndex(predicate: (value: T, index: number, array: this) => boolean): number {
    for (let index = this.checkedLength() - 1; index >= 0; index -= 1) {
      if (index < this.length && predicate(this.load(index), index, this)) {
        return index;
      }
    }
    return -1;
  }

  forEach(action: (value: T, index: number, array: this) => void): void {
    const length = this.checkedLength();
    for (let index = 0; index < length && index < this.length; index += 1) {
      action(this.load(index), index, this);
    }
  }

  includes(search: T, from?: number): boolean {
    const length = this.checkedLength();
    const isNaN = search !== search;
    for (let index = from === undefined ? 0 : position(from, length); index < length; index += 1) {
      const value = this.load(index);
      if (value === search || (isNaN && value !== value)) {
        return true;
      }
    }
    return false;
  }

  indexOf(search: T, from?: number): number {
    const length = this.checkedLength();
    for (let index = from === undefined ? 0 : position(from, length); index < length; index += 1) {
      if (this.load(index) === search) {
        return index;
      }
    }
    return -1;
  }

  join(separator?: string): string {
    const length = this.checkedLength();
    const texts: string[] = [];
    for (let index = 0; index < length; index += 1) {
      texts.push(textOf(this.load(index)));
    }
    return stringJoin(texts, separator ?? ",");
  }

  /** `from` has no element when the call gives none: `undefined` is the place 0. */
  lastIndexOf(search: T, ...from: (number | undefined)[]): number {
    const length = this.checkedLength();
    const start = from.length === 0 ? length - 1 : integer(from[0] ?? 0);
    const place = start < 0 ? length + start : start;
    for (let index = place < length ? place : length - 1; index >= 0; index -= 1) {
      if (this.load(index) === search) {
        return index;
      }
    }
    return -1;
  }

  map(change: (value: T, index: number, array: this) => T): this {
    const length = this.checkedLength();
    const made = this.make(length);
    for (let index = 0; index < length && index < this.length; index += 1) {
      made.#store(index, change(this.load(index), index, this));
    }
    return made;
  }

  reduce<U = T>(step: (last: U, value: T, index: number, array: this) => U, ...first: U[]): U {
    const length = this.checkedLength();
    let index = 0;
    if (first.length === 0) {
      if (length === 0) {
        throw emptyReduce();
      }
      first.push(retyped<T, U>(this.load(0)));
      index = 1;
    }
    let last = elementAt(first, 0);
    for (; index < length && index < this.length; index += 1) {
      last = step(last, this.load(index), index, this);
    }
    return last;
  }

  reduceRight<U = T>(step: (last: U, value: T, index: number, array: this) => U, ...first: U[]): U {
    let index = this.checkedLength() - 1;
    if (first.length === 0) {
      if (index < 0) {
        throw emptyReduce();
      }
      first.push(retyped<T, U>(this.load(index)));
      index -= 1;
    }
    let last = elementAt(first, 0);
    for (; index >= 0; index -= 1) {
      if (index < this.length) {
        last = step(last, this.load(index), index, this);
      }
    }
    return last;
  }

  reverse(): this {
    let high = this.checkedLength() - 1;
    for (let low = 0; low < high; low += 1) {
      const value = this.load(low);
      this.#store(low, this.load(high));
      this.#store(high, value);
      high -= 1;
    }
    return this;
  }

  set(source: TypedArray<number, T> | readonly T[], offset?: number): void {
    const at = offset === undefined ? 0 : integer(offset);
    if (at < 0) {
      throw outOfRange("offset is out of bounds");
    }
    const length = this.checkedLength();
    const count = source instanceof TypedArray ? source.checkedLength() : source.length;
    if (at + count > length) {
      throw outOfRange("offset is out of bounds");
    }
    this.#write(source, at, count);
  }

  slice(start?: number, end?: number): this {
    const length = this.checkedLength();
    const first = start === undefined ? 0 : position(start, length);
    const last = end === undefined ? length : position(end, length);
    const count = last > first ? last - first : 0;
    const made = this.make(count);
    const width = elementWidth<Kind>();
    bytesCopy(made.#bytes, 0, this.#bytes, (this.#first + first) * width, count * width);
    return made;
  }

  some(predicate: (value: T, index: number, array: this) => boolean): boolean {
    return this.findIndex(predicate) >= 0;
  }

  sort(compare?: (a: T, b: T) => number): this {
    const length = this.checkedLength();
    if (compare === undefined) {
      const width = elementWidth<Kind>();
      const start = this.#first * width;
      bytesSort(this.#bytes, elementNumber<Kind>(), start, start + length * width);
      return this;
    }
    const values: T[] = [];
    for (let index = 0; index < length; index += 1) {
      values.push(this.load(index));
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
      return this.view(this.#buffer, offset);
    }
    const last = end === undefined ? length : position(end, length);
    return this.view(this.#buffer, offset, last > first ? last - first : 0);
  }

  toReversed(): this {
    return this.slice().reverse();
  }

  toSorted(compare?: (a: T, b: T) => number): this {
    return this.slice().sort(compare);
  }

  toString(): string {
    return this.join();
  }

  with(index: number, value: T): this {
    const length = this.checkedLength();
    const whole = integer(index);
    const place = whole < 0 ? length + whole : whole;
    if (place < 0 || place >= length) {
      throw outOfRange("Invalid typed array index");
    }
    const made = this.slice();
    made.#store(place, value);
    return made;
  }
}

function emptyReduce(): TypeError {
  const error = new TypeError("Reduce of empty array with no initial value");
  error.code = "ERR_EMPTY_REDUCE";
  return error;
}

/** What `from` of a class of typed arrays reads from `source`, each value changed by `map`. */
export function valuesFrom<U, T extends number | bigint>(
  source: TypedArray<number, T> | readonly U[],
  map?: (value: U, index: number) => T,
): T[] {
  const values: T[] = [];
  if (source instanceof TypedArray) {
    const length = source.checkedLength();
    for (let index = 0; index < length && index < source.length; index += 1) {
      const value = source.load(index);
      values.push(map === undefined ? value : map(retyped<T, U>(value), index));
    }
    return values;
  }
  let index = 0;
  for (const value of source) {
    values.push(map === undefined ? retyped<U, T>(value) : map(value, index));
    index += 1;
  }
  return values;
}
