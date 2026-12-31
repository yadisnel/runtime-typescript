// The declarations of the standard library that rt's checker reads: the signatures of the lib.*.d.ts files of
// TypeScript 7.0.2 for the lib option of an rt project, under the Apache-2.0 license in typescript-lib.LICENSE, for the
// names listed here. globals.d.ts has the other names of the language and web.d.ts those of the web standards; a name of
// lib-names.txt that no file declares is an error (`strict::missing-library`). What the checker models itself
// (numbers, the elements and the indexes of arrays, `Symbol`, `console`, the utility types and `FlatArray`) is not here. A
// method of an array that returns `this` is declared to return `T[]`. A type of the namespace `Intl` is declared here as
// `Intl$Name`, which a program reaches as `Intl.Name` and in no other way.

interface Date {
  toString(): string;
  toDateString(): string;
  toTimeString(): string;
  toLocaleString(locales?: string | string[], options?: Intl$DateTimeFormatOptions): string;
  toLocaleString(locales?: Intl$LocalesArgument, options?: Intl$DateTimeFormatOptions): string;
  toLocaleDateString(locales?: string | string[], options?: Intl$DateTimeFormatOptions): string;
  toLocaleDateString(locales?: Intl$LocalesArgument, options?: Intl$DateTimeFormatOptions): string;
  toLocaleTimeString(locales?: string | string[], options?: Intl$DateTimeFormatOptions): string;
  toLocaleTimeString(locales?: Intl$LocalesArgument, options?: Intl$DateTimeFormatOptions): string;
  valueOf(): number;
  getTime(): number;
  getFullYear(): number;
  getUTCFullYear(): number;
  getMonth(): number;
  getUTCMonth(): number;
  getDate(): number;
  getUTCDate(): number;
  getDay(): number;
  getUTCDay(): number;
  getHours(): number;
  getUTCHours(): number;
  getMinutes(): number;
  getUTCMinutes(): number;
  getSeconds(): number;
  getUTCSeconds(): number;
  getMilliseconds(): number;
  getUTCMilliseconds(): number;
  getTimezoneOffset(): number;
  setTime(time: number): number;
  setMilliseconds(ms: number): number;
  setUTCMilliseconds(ms: number): number;
  setSeconds(sec: number, ms?: number): number;
  setUTCSeconds(sec: number, ms?: number): number;
  setMinutes(min: number, sec?: number, ms?: number): number;
  setUTCMinutes(min: number, sec?: number, ms?: number): number;
  setHours(hours: number, min?: number, sec?: number, ms?: number): number;
  setUTCHours(hours: number, min?: number, sec?: number, ms?: number): number;
  setDate(date: number): number;
  setUTCDate(date: number): number;
  setMonth(month: number, date?: number): number;
  setUTCMonth(month: number, date?: number): number;
  setFullYear(year: number, month?: number, date?: number): number;
  setUTCFullYear(year: number, month?: number, date?: number): number;
  toUTCString(): string;
  toISOString(): string;
  toJSON(key?: any): string;
}
interface DateConstructor {
  new (value: number | string | Date): Date;
  new (): Date;
  new (value: number | string): Date;
  new (year: number, monthIndex: number, date?: number, hours?: number, minutes?: number, seconds?: number, ms?: number): Date;
  (): string;
  readonly prototype: Date;
  parse(s: string): number;
  UTC(year: number, monthIndex?: number, date?: number, hours?: number, minutes?: number, seconds?: number, ms?: number): number;
  now(): number;
}
declare var Date: DateConstructor;

interface RegExpIndicesArray extends Array<[number, number] | undefined> {
  groups?: { [key: string]: [number, number] };
}
interface RegExpStringIterator<T> extends IteratorObject<T, undefined, unknown> {
  [Symbol.iterator](): RegExpStringIterator<T>;
}
interface RegExpMatchArray extends Array<string> {
  indices?: RegExpIndicesArray;
  index?: number;
  input?: string;
  0: string;
  groups?: { [key: string]: string };
}
interface RegExpExecArray extends Array<string> {
  indices?: RegExpIndicesArray;
  index: number;
  input: string;
  0: string;
  groups?: { [key: string]: string };
}
interface RegExp {
  exec(string: string): RegExpExecArray | null;
  test(string: string): boolean;
  toString(): string;
  readonly source: string;
  readonly global: boolean;
  readonly ignoreCase: boolean;
  readonly multiline: boolean;
  readonly flags: string;
  readonly sticky: boolean;
  readonly unicode: boolean;
  readonly dotAll: boolean;
  readonly hasIndices: boolean;
  readonly unicodeSets: boolean;
  lastIndex: number;
  compile(pattern: string, flags?: string): any;
  [Symbol.match](string: string): RegExpMatchArray | null;
  [Symbol.matchAll](str: string): RegExpStringIterator<RegExpExecArray>;
  [Symbol.replace](string: string, replaceValue: string): string;
  [Symbol.replace](string: string, replacer: (substring: string, ...args: any[]) => string): string;
  [Symbol.search](string: string): number;
  [Symbol.split](string: string, limit?: number): string[];
}
interface RegExpConstructor {
  input: string;
  lastMatch: string;
  lastParen: string;
  leftContext: string;
  rightContext: string;
  $1: string;
  $2: string;
  $3: string;
  $4: string;
  $5: string;
  $6: string;
  $7: string;
  $8: string;
  $9: string;
  readonly [Symbol.species]: any;
  new (pattern: RegExp | string, flags?: string): RegExp;
  (pattern: RegExp | string, flags?: string): RegExp;
  readonly prototype: RegExp;
  escape(string: string): string;
}
declare var RegExp: RegExpConstructor;

interface Map<K, V> {
  readonly [Symbol.toStringTag]: string;
  clear(): void;
  delete(key: K): boolean;
  forEach(callbackfn: (value: V, key: K, map: Map<K, V>) => void, thisArg?: any): void;
  get(key: K): V | undefined;
  has(key: K): boolean;
  set(key: K, value: V): this;
  readonly size: number;
  entries(): MapIterator<[K, V]>;
  keys(): MapIterator<K>;
  values(): MapIterator<V>;
  [Symbol.iterator](): MapIterator<[K, V]>;
}
interface MapConstructor {
  readonly [Symbol.species]: any;
  new (): Map<any, any>;
  new <K, V>(entries?: Iterable<readonly [K, V]> | null): Map<K, V>;
  new <K, V>(entries?: readonly (readonly [K, V])[] | null): Map<K, V>;
  readonly prototype: Map<any, any>;
  groupBy<K, T>(items: Iterable<T>, keySelector: (item: T, index: number) => K): Map<K, T[]>;
}
declare var Map: MapConstructor;

interface ReadonlyMap<K, V> {
  forEach(callbackfn: (value: V, key: K, map: ReadonlyMap<K, V>) => void, thisArg?: any): void;
  get(key: K): V | undefined;
  has(key: K): boolean;
  readonly size: number;
  entries(): MapIterator<[K, V]>;
  keys(): MapIterator<K>;
  values(): MapIterator<V>;
  [Symbol.iterator](): MapIterator<[K, V]>;
}
interface ReadonlySetLike<T> {
  keys(): Iterator<T>;
  has(value: T): boolean;
  readonly size: number;
}
interface Set<T> {
  readonly [Symbol.toStringTag]: string;
  add(value: T): this;
  clear(): void;
  delete(value: T): boolean;
  forEach(callbackfn: (value: T, value2: T, set: Set<T>) => void, thisArg?: any): void;
  has(value: T): boolean;
  readonly size: number;
  entries(): SetIterator<[T, T]>;
  keys(): SetIterator<T>;
  values(): SetIterator<T>;
  union<U>(other: ReadonlySetLike<U>): Set<T | U>;
  intersection<U>(other: ReadonlySetLike<U>): Set<T & U>;
  difference<U>(other: ReadonlySetLike<U>): Set<T>;
  symmetricDifference<U>(other: ReadonlySetLike<U>): Set<T | U>;
  isSubsetOf(other: ReadonlySetLike<unknown>): boolean;
  isSupersetOf(other: ReadonlySetLike<unknown>): boolean;
  isDisjointFrom(other: ReadonlySetLike<unknown>): boolean;
  [Symbol.iterator](): SetIterator<T>;
}
interface ReadonlySet<T> {
  forEach(callbackfn: (value: T, value2: T, set: ReadonlySet<T>) => void, thisArg?: any): void;
  has(value: T): boolean;
  readonly size: number;
  entries(): SetIterator<[T, T]>;
  keys(): SetIterator<T>;
  values(): SetIterator<T>;
  union<U>(other: ReadonlySetLike<U>): Set<T | U>;
  intersection<U>(other: ReadonlySetLike<U>): Set<T & U>;
  difference<U>(other: ReadonlySetLike<U>): Set<T>;
  symmetricDifference<U>(other: ReadonlySetLike<U>): Set<T | U>;
  isSubsetOf(other: ReadonlySetLike<unknown>): boolean;
  isSupersetOf(other: ReadonlySetLike<unknown>): boolean;
  isDisjointFrom(other: ReadonlySetLike<unknown>): boolean;
  [Symbol.iterator](): SetIterator<T>;
}
interface SetConstructor {
  readonly [Symbol.species]: any;
  new <T>(values?: Iterable<T> | null): Set<T>;
  new <T = any>(values?: readonly T[] | null): Set<T>;
  readonly prototype: Set<any>;
}
declare var Set: SetConstructor;
type WeakKey = WeakKeyTypes[keyof WeakKeyTypes];
interface WeakKeyTypes {
  object: object;
  symbol: symbol;
}
interface WeakMap<K extends WeakKey, V> {
  readonly [Symbol.toStringTag]: string;
  delete(key: K): boolean;
  get(key: K): V | undefined;
  has(key: K): boolean;
  set(key: K, value: V): this;
}
interface WeakMapConstructor {
  new <K extends WeakKey = WeakKey, V = any>(entries?: Iterable<readonly [K, V]> | null): WeakMap<K, V>;
  new <K extends WeakKey = WeakKey, V = any>(entries?: readonly (readonly [K, V])[] | null): WeakMap<K, V>;
  readonly prototype: WeakMap<WeakKey, any>;
}
declare var WeakMap: WeakMapConstructor;
interface WeakSet<T extends WeakKey> {
  readonly [Symbol.toStringTag]: string;
  add(value: T): this;
  delete(value: T): boolean;
  has(value: T): boolean;
}
interface WeakSetConstructor {
  new <T extends WeakKey = WeakKey>(values?: Iterable<T> | null): WeakSet<T>;
  new <T extends WeakKey = WeakKey>(values?: readonly T[] | null): WeakSet<T>;
  readonly prototype: WeakSet<WeakKey>;
}
declare var WeakSet: WeakSetConstructor;

interface IteratorObject<T, TReturn = unknown, TNext = unknown> {
  next(value?: TNext): IteratorResult<T, TReturn>;
  return?(value?: TReturn): IteratorResult<T, TReturn>;
  throw?(e?: any): IteratorResult<T, TReturn>;
  readonly [Symbol.toStringTag]: string;
  [Symbol.iterator](): IteratorObject<T, TReturn, TNext>;
  map<U>(callbackfn: (value: T, index: number) => U): IteratorObject<U, undefined, unknown>;
  filter<S extends T>(predicate: (value: T, index: number) => value is S): IteratorObject<S, undefined, unknown>;
  filter(predicate: (value: T, index: number) => unknown): IteratorObject<T, undefined, unknown>;
  take(limit: number): IteratorObject<T, undefined, unknown>;
  drop(count: number): IteratorObject<T, undefined, unknown>;
  flatMap<U>(
    callback: (value: T, index: number) => Iterator<U, unknown, undefined> | Iterable<U, unknown, undefined>,
  ): IteratorObject<U, undefined, unknown>;
  reduce(callbackfn: (previousValue: T, currentValue: T, currentIndex: number) => T): T;
  reduce(callbackfn: (previousValue: T, currentValue: T, currentIndex: number) => T, initialValue: T): T;
  reduce<U>(callbackfn: (previousValue: U, currentValue: T, currentIndex: number) => U, initialValue: U): U;
  toArray(): T[];
  forEach(callbackfn: (value: T, index: number) => void): void;
  some(predicate: (value: T, index: number) => unknown): boolean;
  every(predicate: (value: T, index: number) => unknown): boolean;
  find<S extends T>(predicate: (value: T, index: number) => value is S): S | undefined;
  find(predicate: (value: T, index: number) => unknown): T | undefined;
}
interface IteratorConstructor {
  readonly prototype: IteratorObject<any, any, any>;
  from<T>(value: Iterator<T, unknown, undefined> | Iterable<T, unknown, undefined>): IteratorObject<T, undefined, unknown>;
}
declare var Iterator: IteratorConstructor & (abstract new <T, TResult = undefined, TNext = unknown>() => IteratorObject<T, TResult, TNext>);
interface ArrayIterator<T> extends IteratorObject<T, undefined, unknown> {
  [Symbol.iterator](): ArrayIterator<T>;
}
interface StringIterator<T> extends IteratorObject<T, undefined, unknown> {
  [Symbol.iterator](): StringIterator<T>;
}
interface MapIterator<T> extends IteratorObject<T, undefined, unknown> {
  [Symbol.iterator](): MapIterator<T>;
}
interface StringIterator<T> extends IteratorObject<T, undefined, unknown> {
  [Symbol.iterator](): StringIterator<T>;
}
interface SetIterator<T> extends IteratorObject<T, undefined, unknown> {
  [Symbol.iterator](): SetIterator<T>;
}
// The value is the first field, as in the steps that V8 makes: the order shows in the text of a step (JD-011).
interface IteratorYieldResult<TYield> {
  value: TYield;
  done?: false;
}
interface IteratorReturnResult<TReturn> {
  value: TReturn;
  done: true;
}
type IteratorResult<T, TReturn = any> = IteratorYieldResult<T> | IteratorReturnResult<TReturn>;
interface Iterator<T, TReturn = any, TNext = any> {
  next(value?: TNext): IteratorResult<T, TReturn>;
  return?(value?: TReturn): IteratorResult<T, TReturn>;
  throw?(e?: any): IteratorResult<T, TReturn>;
}
interface Iterable<T, TReturn = any, TNext = any> {
  [Symbol.iterator](): Iterator<T, TReturn, TNext>;
}
interface IterableIterator<T, TReturn = any, TNext = any> extends Iterator<T, TReturn, TNext> {
  [Symbol.iterator](): IterableIterator<T, TReturn, TNext>;
}
interface Generator<T = unknown, TReturn = any, TNext = any> extends IteratorObject<T, TReturn, TNext> {
  next(value?: TNext): IteratorResult<T, TReturn>;
  return(value: TReturn): IteratorResult<T, TReturn>;
  throw(e: any): IteratorResult<T, TReturn>;
  [Symbol.iterator](): Generator<T, TReturn, TNext>;
}
interface AsyncIterator<T, TReturn = any, TNext = any> {
  next(value?: TNext): Promise<IteratorResult<T, TReturn>>;
  return?(value?: TReturn | PromiseLike<TReturn>): Promise<IteratorResult<T, TReturn>>;
  throw?(e?: any): Promise<IteratorResult<T, TReturn>>;
}
interface AsyncIterable<T, TReturn = any, TNext = any> {
  [Symbol.asyncIterator](): AsyncIterator<T, TReturn, TNext>;
}
interface AsyncIterableIterator<T, TReturn = any, TNext = any> extends AsyncIterator<T, TReturn, TNext> {
  [Symbol.asyncIterator](): AsyncIterableIterator<T, TReturn, TNext>;
}
interface AsyncGenerator<T = unknown, TReturn = any, TNext = any> {
  next(value?: TNext): Promise<IteratorResult<T, TReturn>>;
  return(value: TReturn | PromiseLike<TReturn>): Promise<IteratorResult<T, TReturn>>;
  throw(e: any): Promise<IteratorResult<T, TReturn>>;
  [Symbol.asyncIterator](): AsyncGenerator<T, TReturn, TNext>;
}

interface PromiseLike<T> {
  then<TResult1 = T, TResult2 = never>(
    onfulfilled?: ((value: T) => TResult1 | PromiseLike<TResult1>) | null,
    onrejected?: ((reason: any) => TResult2 | PromiseLike<TResult2>) | null,
  ): PromiseLike<TResult1 | TResult2>;
}
interface Promise<T> {
  then<TResult1 = T, TResult2 = never>(
    onfulfilled?: ((value: T) => TResult1 | PromiseLike<TResult1>) | null,
    onrejected?: ((reason: any) => TResult2 | PromiseLike<TResult2>) | null,
  ): Promise<TResult1 | TResult2>;
  catch<TResult = never>(
    onrejected?: ((reason: any) => TResult | PromiseLike<TResult>) | null,
  ): Promise<T | TResult>;
  finally(onfinally?: (() => void) | null): Promise<T>;
}
interface PromiseFulfilledResult<T> {
  status: "fulfilled";
  value: T;
}
interface PromiseRejectedResult {
  status: "rejected";
  reason: any;
}
type PromiseSettledResult<T> = PromiseFulfilledResult<T> | PromiseRejectedResult;

interface Math {
  readonly E: number;
  readonly LN10: number;
  readonly LN2: number;
  readonly LOG2E: number;
  readonly LOG10E: number;
  readonly PI: number;
  readonly SQRT1_2: number;
  readonly SQRT2: number;
  abs(x: number): number;
  acos(x: number): number;
  acosh(x: number): number;
  asin(x: number): number;
  asinh(x: number): number;
  atan(x: number): number;
  atanh(x: number): number;
  atan2(y: number, x: number): number;
  cbrt(x: number): number;
  ceil(x: number): number;
  clz32(x: number): number;
  cos(x: number): number;
  cosh(x: number): number;
  exp(x: number): number;
  expm1(x: number): number;
  floor(x: number): number;
  f16round(x: number): number;
  fround(x: number): number;
  hypot(...values: number[]): number;
  imul(x: number, y: number): number;
  log(x: number): number;
  log10(x: number): number;
  log1p(x: number): number;
  log2(x: number): number;
  max(...values: number[]): number;
  min(...values: number[]): number;
  pow(x: number, y: number): number;
  random(): number;
  round(x: number): number;
  sign(x: number): number;
  sin(x: number): number;
  sinh(x: number): number;
  sqrt(x: number): number;
  tan(x: number): number;
  tanh(x: number): number;
  trunc(x: number): number;
}
declare var Math: Math;

interface ArrayBuffer {
  readonly [Symbol.toStringTag]: "ArrayBuffer";
  readonly byteLength: number;
  readonly maxByteLength: number;
  readonly resizable: boolean;
  readonly detached: boolean;
  slice(begin?: number, end?: number): ArrayBuffer;
  resize(newByteLength?: number): void;
  transfer(newByteLength?: number): ArrayBuffer;
  transferToFixedLength(newByteLength?: number): ArrayBuffer;
}
interface ArrayBufferConstructor {
  readonly [Symbol.species]: any;
  readonly prototype: ArrayBuffer;
  new (): ArrayBuffer;
  new (byteLength: number, options?: { maxByteLength?: number }): ArrayBuffer;
  new (byteLength: number): ArrayBuffer;
  isView(arg: any): arg is ArrayBufferView;
}
declare var ArrayBuffer: ArrayBufferConstructor;
type ArrayBufferLike = ArrayBuffer | SharedArrayBuffer;
interface ArrayBufferView<TArrayBuffer extends ArrayBufferLike = ArrayBufferLike> {
  readonly buffer: TArrayBuffer;
  readonly byteLength: number;
  readonly byteOffset: number;
}
interface DataView<TArrayBuffer extends ArrayBufferLike = ArrayBufferLike> {
  readonly [Symbol.toStringTag]: string;
  readonly buffer: TArrayBuffer;
  readonly byteLength: number;
  readonly byteOffset: number;
  getFloat16(byteOffset: number, littleEndian?: boolean): number;
  getFloat32(byteOffset: number, littleEndian?: boolean): number;
  getFloat64(byteOffset: number, littleEndian?: boolean): number;
  getInt8(byteOffset: number): number;
  getInt16(byteOffset: number, littleEndian?: boolean): number;
  getInt32(byteOffset: number, littleEndian?: boolean): number;
  getUint8(byteOffset: number): number;
  getUint16(byteOffset: number, littleEndian?: boolean): number;
  getUint32(byteOffset: number, littleEndian?: boolean): number;
  getBigInt64(byteOffset: number, littleEndian?: boolean): bigint;
  getBigUint64(byteOffset: number, littleEndian?: boolean): bigint;
  setFloat16(byteOffset: number, value: number, littleEndian?: boolean): void;
  setFloat32(byteOffset: number, value: number, littleEndian?: boolean): void;
  setFloat64(byteOffset: number, value: number, littleEndian?: boolean): void;
  setInt8(byteOffset: number, value: number): void;
  setInt16(byteOffset: number, value: number, littleEndian?: boolean): void;
  setInt32(byteOffset: number, value: number, littleEndian?: boolean): void;
  setUint8(byteOffset: number, value: number): void;
  setUint16(byteOffset: number, value: number, littleEndian?: boolean): void;
  setUint32(byteOffset: number, value: number, littleEndian?: boolean): void;
  setBigInt64(byteOffset: number, value: bigint, littleEndian?: boolean): void;
  setBigUint64(byteOffset: number, value: bigint, littleEndian?: boolean): void;
}
interface DataViewConstructor {
  readonly prototype: DataView<ArrayBufferLike>;
  new <TArrayBuffer extends ArrayBufferLike>(buffer: TArrayBuffer, byteOffset?: number, byteLength?: number): DataView<TArrayBuffer>;
}
declare var DataView: DataViewConstructor;

interface Int8Array<TArrayBuffer extends ArrayBufferLike = ArrayBufferLike> {
  readonly [Symbol.toStringTag]: "Int8Array";
  readonly BYTES_PER_ELEMENT: number;
  readonly buffer: TArrayBuffer;
  readonly byteLength: number;
  readonly byteOffset: number;
  readonly length: number;
  at(index: number): number | undefined;
  copyWithin(target: number, start: number, end?: number): Int8Array<TArrayBuffer>;
  entries(): ArrayIterator<[number, number]>;
  every(predicate: (value: number, index: number, array: Int8Array<TArrayBuffer>) => unknown, thisArg?: any): boolean;
  fill(value: number, start?: number, end?: number): Int8Array<TArrayBuffer>;
  filter(predicate: (value: number, index: number, array: Int8Array<TArrayBuffer>) => any, thisArg?: any): Int8Array<ArrayBuffer>;
  find(predicate: (value: number, index: number, obj: Int8Array<TArrayBuffer>) => boolean, thisArg?: any): number | undefined;
  findIndex(predicate: (value: number, index: number, obj: Int8Array<TArrayBuffer>) => boolean, thisArg?: any): number;
  findLast<S extends number>(predicate: (value: number, index: number, array: Int8Array<TArrayBuffer>) => value is S, thisArg?: any): S | undefined;
  findLast(predicate: (value: number, index: number, array: Int8Array<TArrayBuffer>) => unknown, thisArg?: any): number | undefined;
  findLastIndex(predicate: (value: number, index: number, array: Int8Array<TArrayBuffer>) => unknown, thisArg?: any): number;
  forEach(callbackfn: (value: number, index: number, array: Int8Array<TArrayBuffer>) => void, thisArg?: any): void;
  includes(searchElement: number, fromIndex?: number): boolean;
  indexOf(searchElement: number, fromIndex?: number): number;
  join(separator?: string): string;
  keys(): ArrayIterator<number>;
  lastIndexOf(searchElement: number, fromIndex?: number): number;
  map(callbackfn: (value: number, index: number, array: Int8Array<TArrayBuffer>) => number, thisArg?: any): Int8Array<ArrayBuffer>;
  reduce(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Int8Array<TArrayBuffer>) => number): number;
  reduce(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Int8Array<TArrayBuffer>) => number, initialValue: number): number;
  reduce<U>(callbackfn: (previousValue: U, currentValue: number, currentIndex: number, array: Int8Array<TArrayBuffer>) => U, initialValue: U): U;
  reduceRight(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Int8Array<TArrayBuffer>) => number): number;
  reduceRight(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Int8Array<TArrayBuffer>) => number, initialValue: number): number;
  reduceRight<U>(callbackfn: (previousValue: U, currentValue: number, currentIndex: number, array: Int8Array<TArrayBuffer>) => U, initialValue: U): U;
  reverse(): Int8Array<TArrayBuffer>;
  set(array: ArrayLike<number>, offset?: number): void;
  slice(start?: number, end?: number): Int8Array<ArrayBuffer>;
  some(predicate: (value: number, index: number, array: Int8Array<TArrayBuffer>) => unknown, thisArg?: any): boolean;
  sort(compareFn?: (a: number, b: number) => number): Int8Array<TArrayBuffer>;
  subarray(begin?: number, end?: number): Int8Array<TArrayBuffer>;
  toLocaleString(): string;
  toLocaleString(locales: string | string[], options?: Intl$NumberFormatOptions): string;
  toReversed(): Int8Array<ArrayBuffer>;
  toSorted(compareFn?: (a: number, b: number) => number): Int8Array<ArrayBuffer>;
  toString(): string;
  values(): ArrayIterator<number>;
  with(index: number, value: number): Int8Array<ArrayBuffer>;
  [Symbol.iterator](): ArrayIterator<number>;
  [index: number]: number;
}
interface Int8ArrayConstructor {
  readonly prototype: Int8Array<ArrayBufferLike>;
  new (): Int8Array<ArrayBuffer>;
  new (elements: Iterable<number>): Int8Array<ArrayBuffer>;
  new (length: number): Int8Array<ArrayBuffer>;
  new (array: ArrayLike<number>): Int8Array<ArrayBuffer>;
  new <TArrayBuffer extends ArrayBufferLike = ArrayBuffer>(buffer: TArrayBuffer, byteOffset?: number, length?: number): Int8Array<TArrayBuffer>;
  new (buffer: ArrayBuffer, byteOffset?: number, length?: number): Int8Array<ArrayBuffer>;
  new (array: ArrayLike<number> | ArrayBuffer): Int8Array<ArrayBuffer>;
  readonly BYTES_PER_ELEMENT: number;
  of(...items: number[]): Int8Array<ArrayBuffer>;
  from(elements: Iterable<number>): Int8Array<ArrayBuffer>;
  from<T>(elements: Iterable<T>, mapfn?: (v: T, k: number) => number, thisArg?: any): Int8Array<ArrayBuffer>;
  from(arrayLike: ArrayLike<number>): Int8Array<ArrayBuffer>;
  from<T>(arrayLike: ArrayLike<T>, mapfn?: (v: T, k: number) => number, thisArg?: any): Int8Array<ArrayBuffer>;
}
declare var Int8Array: Int8ArrayConstructor;

interface Uint8Array<TArrayBuffer extends ArrayBufferLike = ArrayBufferLike> {
  readonly [Symbol.toStringTag]: "Uint8Array";
  readonly BYTES_PER_ELEMENT: number;
  readonly buffer: TArrayBuffer;
  readonly byteLength: number;
  readonly byteOffset: number;
  readonly length: number;
  at(index: number): number | undefined;
  copyWithin(target: number, start: number, end?: number): Uint8Array<TArrayBuffer>;
  entries(): ArrayIterator<[number, number]>;
  every(predicate: (value: number, index: number, array: Uint8Array<TArrayBuffer>) => unknown, thisArg?: any): boolean;
  fill(value: number, start?: number, end?: number): Uint8Array<TArrayBuffer>;
  filter(predicate: (value: number, index: number, array: Uint8Array<TArrayBuffer>) => any, thisArg?: any): Uint8Array<ArrayBuffer>;
  find(predicate: (value: number, index: number, obj: Uint8Array<TArrayBuffer>) => boolean, thisArg?: any): number | undefined;
  findIndex(predicate: (value: number, index: number, obj: Uint8Array<TArrayBuffer>) => boolean, thisArg?: any): number;
  findLast<S extends number>(predicate: (value: number, index: number, array: Uint8Array<TArrayBuffer>) => value is S, thisArg?: any): S | undefined;
  findLast(predicate: (value: number, index: number, array: Uint8Array<TArrayBuffer>) => unknown, thisArg?: any): number | undefined;
  findLastIndex(predicate: (value: number, index: number, array: Uint8Array<TArrayBuffer>) => unknown, thisArg?: any): number;
  forEach(callbackfn: (value: number, index: number, array: Uint8Array<TArrayBuffer>) => void, thisArg?: any): void;
  includes(searchElement: number, fromIndex?: number): boolean;
  indexOf(searchElement: number, fromIndex?: number): number;
  join(separator?: string): string;
  keys(): ArrayIterator<number>;
  lastIndexOf(searchElement: number, fromIndex?: number): number;
  map(callbackfn: (value: number, index: number, array: Uint8Array<TArrayBuffer>) => number, thisArg?: any): Uint8Array<ArrayBuffer>;
  reduce(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Uint8Array<TArrayBuffer>) => number): number;
  reduce(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Uint8Array<TArrayBuffer>) => number, initialValue: number): number;
  reduce<U>(callbackfn: (previousValue: U, currentValue: number, currentIndex: number, array: Uint8Array<TArrayBuffer>) => U, initialValue: U): U;
  reduceRight(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Uint8Array<TArrayBuffer>) => number): number;
  reduceRight(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Uint8Array<TArrayBuffer>) => number, initialValue: number): number;
  reduceRight<U>(callbackfn: (previousValue: U, currentValue: number, currentIndex: number, array: Uint8Array<TArrayBuffer>) => U, initialValue: U): U;
  reverse(): Uint8Array<TArrayBuffer>;
  set(array: ArrayLike<number>, offset?: number): void;
  slice(start?: number, end?: number): Uint8Array<ArrayBuffer>;
  some(predicate: (value: number, index: number, array: Uint8Array<TArrayBuffer>) => unknown, thisArg?: any): boolean;
  sort(compareFn?: (a: number, b: number) => number): Uint8Array<TArrayBuffer>;
  subarray(begin?: number, end?: number): Uint8Array<TArrayBuffer>;
  toLocaleString(): string;
  toLocaleString(locales: string | string[], options?: Intl$NumberFormatOptions): string;
  toReversed(): Uint8Array<ArrayBuffer>;
  toSorted(compareFn?: (a: number, b: number) => number): Uint8Array<ArrayBuffer>;
  toString(): string;
  values(): ArrayIterator<number>;
  with(index: number, value: number): Uint8Array<ArrayBuffer>;
  [Symbol.iterator](): ArrayIterator<number>;
  toBase64(options?: { alphabet?: "base64" | "base64url" | undefined; omitPadding?: boolean | undefined }): string;
  setFromBase64(
    string: string,
    options?: {
      alphabet?: "base64" | "base64url" | undefined;
      lastChunkHandling?: "loose" | "strict" | "stop-before-partial" | undefined;
    },
  ): { read: number; written: number };
  toHex(): string;
  setFromHex(string: string): { read: number; written: number };
  [index: number]: number;
}
interface Uint8ArrayConstructor {
  readonly prototype: Uint8Array<ArrayBufferLike>;
  new (): Uint8Array<ArrayBuffer>;
  new (elements: Iterable<number>): Uint8Array<ArrayBuffer>;
  new (length: number): Uint8Array<ArrayBuffer>;
  new (array: ArrayLike<number>): Uint8Array<ArrayBuffer>;
  new <TArrayBuffer extends ArrayBufferLike = ArrayBuffer>(buffer: TArrayBuffer, byteOffset?: number, length?: number): Uint8Array<TArrayBuffer>;
  new (buffer: ArrayBuffer, byteOffset?: number, length?: number): Uint8Array<ArrayBuffer>;
  new (array: ArrayLike<number> | ArrayBuffer): Uint8Array<ArrayBuffer>;
  readonly BYTES_PER_ELEMENT: number;
  of(...items: number[]): Uint8Array<ArrayBuffer>;
  from(elements: Iterable<number>): Uint8Array<ArrayBuffer>;
  from<T>(elements: Iterable<T>, mapfn?: (v: T, k: number) => number, thisArg?: any): Uint8Array<ArrayBuffer>;
  from(arrayLike: ArrayLike<number>): Uint8Array<ArrayBuffer>;
  from<T>(arrayLike: ArrayLike<T>, mapfn?: (v: T, k: number) => number, thisArg?: any): Uint8Array<ArrayBuffer>;
  fromBase64(
    string: string,
    options?: {
      alphabet?: "base64" | "base64url" | undefined;
      lastChunkHandling?: "loose" | "strict" | "stop-before-partial" | undefined;
    },
  ): Uint8Array<ArrayBuffer>;
  fromHex(string: string): Uint8Array<ArrayBuffer>;
}
declare var Uint8Array: Uint8ArrayConstructor;

interface Uint8ClampedArray<TArrayBuffer extends ArrayBufferLike = ArrayBufferLike> {
  readonly [Symbol.toStringTag]: "Uint8ClampedArray";
  readonly BYTES_PER_ELEMENT: number;
  readonly buffer: TArrayBuffer;
  readonly byteLength: number;
  readonly byteOffset: number;
  readonly length: number;
  at(index: number): number | undefined;
  copyWithin(target: number, start: number, end?: number): Uint8ClampedArray<TArrayBuffer>;
  entries(): ArrayIterator<[number, number]>;
  every(predicate: (value: number, index: number, array: Uint8ClampedArray<TArrayBuffer>) => unknown, thisArg?: any): boolean;
  fill(value: number, start?: number, end?: number): Uint8ClampedArray<TArrayBuffer>;
  filter(predicate: (value: number, index: number, array: Uint8ClampedArray<TArrayBuffer>) => any, thisArg?: any): Uint8ClampedArray<ArrayBuffer>;
  find(predicate: (value: number, index: number, obj: Uint8ClampedArray<TArrayBuffer>) => boolean, thisArg?: any): number | undefined;
  findIndex(predicate: (value: number, index: number, obj: Uint8ClampedArray<TArrayBuffer>) => boolean, thisArg?: any): number;
  findLast<S extends number>(predicate: (value: number, index: number, array: Uint8ClampedArray<TArrayBuffer>) => value is S, thisArg?: any): S | undefined;
  findLast(predicate: (value: number, index: number, array: Uint8ClampedArray<TArrayBuffer>) => unknown, thisArg?: any): number | undefined;
  findLastIndex(predicate: (value: number, index: number, array: Uint8ClampedArray<TArrayBuffer>) => unknown, thisArg?: any): number;
  forEach(callbackfn: (value: number, index: number, array: Uint8ClampedArray<TArrayBuffer>) => void, thisArg?: any): void;
  includes(searchElement: number, fromIndex?: number): boolean;
  indexOf(searchElement: number, fromIndex?: number): number;
  join(separator?: string): string;
  keys(): ArrayIterator<number>;
  lastIndexOf(searchElement: number, fromIndex?: number): number;
  map(callbackfn: (value: number, index: number, array: Uint8ClampedArray<TArrayBuffer>) => number, thisArg?: any): Uint8ClampedArray<ArrayBuffer>;
  reduce(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Uint8ClampedArray<TArrayBuffer>) => number): number;
  reduce(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Uint8ClampedArray<TArrayBuffer>) => number, initialValue: number): number;
  reduce<U>(callbackfn: (previousValue: U, currentValue: number, currentIndex: number, array: Uint8ClampedArray<TArrayBuffer>) => U, initialValue: U): U;
  reduceRight(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Uint8ClampedArray<TArrayBuffer>) => number): number;
  reduceRight(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Uint8ClampedArray<TArrayBuffer>) => number, initialValue: number): number;
  reduceRight<U>(callbackfn: (previousValue: U, currentValue: number, currentIndex: number, array: Uint8ClampedArray<TArrayBuffer>) => U, initialValue: U): U;
  reverse(): Uint8ClampedArray<TArrayBuffer>;
  set(array: ArrayLike<number>, offset?: number): void;
  slice(start?: number, end?: number): Uint8ClampedArray<ArrayBuffer>;
  some(predicate: (value: number, index: number, array: Uint8ClampedArray<TArrayBuffer>) => unknown, thisArg?: any): boolean;
  sort(compareFn?: (a: number, b: number) => number): Uint8ClampedArray<TArrayBuffer>;
  subarray(begin?: number, end?: number): Uint8ClampedArray<TArrayBuffer>;
  toLocaleString(): string;
  toLocaleString(locales: string | string[], options?: Intl$NumberFormatOptions): string;
  toReversed(): Uint8ClampedArray<ArrayBuffer>;
  toSorted(compareFn?: (a: number, b: number) => number): Uint8ClampedArray<ArrayBuffer>;
  toString(): string;
  values(): ArrayIterator<number>;
  with(index: number, value: number): Uint8ClampedArray<ArrayBuffer>;
  [Symbol.iterator](): ArrayIterator<number>;
  [index: number]: number;
}
interface Uint8ClampedArrayConstructor {
  readonly prototype: Uint8ClampedArray<ArrayBufferLike>;
  new (): Uint8ClampedArray<ArrayBuffer>;
  new (elements: Iterable<number>): Uint8ClampedArray<ArrayBuffer>;
  new (length: number): Uint8ClampedArray<ArrayBuffer>;
  new (array: ArrayLike<number>): Uint8ClampedArray<ArrayBuffer>;
  new <TArrayBuffer extends ArrayBufferLike = ArrayBuffer>(buffer: TArrayBuffer, byteOffset?: number, length?: number): Uint8ClampedArray<TArrayBuffer>;
  new (buffer: ArrayBuffer, byteOffset?: number, length?: number): Uint8ClampedArray<ArrayBuffer>;
  new (array: ArrayLike<number> | ArrayBuffer): Uint8ClampedArray<ArrayBuffer>;
  readonly BYTES_PER_ELEMENT: number;
  of(...items: number[]): Uint8ClampedArray<ArrayBuffer>;
  from(elements: Iterable<number>): Uint8ClampedArray<ArrayBuffer>;
  from<T>(elements: Iterable<T>, mapfn?: (v: T, k: number) => number, thisArg?: any): Uint8ClampedArray<ArrayBuffer>;
  from(arrayLike: ArrayLike<number>): Uint8ClampedArray<ArrayBuffer>;
  from<T>(arrayLike: ArrayLike<T>, mapfn?: (v: T, k: number) => number, thisArg?: any): Uint8ClampedArray<ArrayBuffer>;
}
declare var Uint8ClampedArray: Uint8ClampedArrayConstructor;

interface Int16Array<TArrayBuffer extends ArrayBufferLike = ArrayBufferLike> {
  readonly [Symbol.toStringTag]: "Int16Array";
  readonly BYTES_PER_ELEMENT: number;
  readonly buffer: TArrayBuffer;
  readonly byteLength: number;
  readonly byteOffset: number;
  readonly length: number;
  at(index: number): number | undefined;
  copyWithin(target: number, start: number, end?: number): Int16Array<TArrayBuffer>;
  entries(): ArrayIterator<[number, number]>;
  every(predicate: (value: number, index: number, array: Int16Array<TArrayBuffer>) => unknown, thisArg?: any): boolean;
  fill(value: number, start?: number, end?: number): Int16Array<TArrayBuffer>;
  filter(predicate: (value: number, index: number, array: Int16Array<TArrayBuffer>) => any, thisArg?: any): Int16Array<ArrayBuffer>;
  find(predicate: (value: number, index: number, obj: Int16Array<TArrayBuffer>) => boolean, thisArg?: any): number | undefined;
  findIndex(predicate: (value: number, index: number, obj: Int16Array<TArrayBuffer>) => boolean, thisArg?: any): number;
  findLast<S extends number>(predicate: (value: number, index: number, array: Int16Array<TArrayBuffer>) => value is S, thisArg?: any): S | undefined;
  findLast(predicate: (value: number, index: number, array: Int16Array<TArrayBuffer>) => unknown, thisArg?: any): number | undefined;
  findLastIndex(predicate: (value: number, index: number, array: Int16Array<TArrayBuffer>) => unknown, thisArg?: any): number;
  forEach(callbackfn: (value: number, index: number, array: Int16Array<TArrayBuffer>) => void, thisArg?: any): void;
  includes(searchElement: number, fromIndex?: number): boolean;
  indexOf(searchElement: number, fromIndex?: number): number;
  join(separator?: string): string;
  keys(): ArrayIterator<number>;
  lastIndexOf(searchElement: number, fromIndex?: number): number;
  map(callbackfn: (value: number, index: number, array: Int16Array<TArrayBuffer>) => number, thisArg?: any): Int16Array<ArrayBuffer>;
  reduce(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Int16Array<TArrayBuffer>) => number): number;
  reduce(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Int16Array<TArrayBuffer>) => number, initialValue: number): number;
  reduce<U>(callbackfn: (previousValue: U, currentValue: number, currentIndex: number, array: Int16Array<TArrayBuffer>) => U, initialValue: U): U;
  reduceRight(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Int16Array<TArrayBuffer>) => number): number;
  reduceRight(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Int16Array<TArrayBuffer>) => number, initialValue: number): number;
  reduceRight<U>(callbackfn: (previousValue: U, currentValue: number, currentIndex: number, array: Int16Array<TArrayBuffer>) => U, initialValue: U): U;
  reverse(): Int16Array<TArrayBuffer>;
  set(array: ArrayLike<number>, offset?: number): void;
  slice(start?: number, end?: number): Int16Array<ArrayBuffer>;
  some(predicate: (value: number, index: number, array: Int16Array<TArrayBuffer>) => unknown, thisArg?: any): boolean;
  sort(compareFn?: (a: number, b: number) => number): Int16Array<TArrayBuffer>;
  subarray(begin?: number, end?: number): Int16Array<TArrayBuffer>;
  toLocaleString(): string;
  toLocaleString(locales: string | string[], options?: Intl$NumberFormatOptions): string;
  toReversed(): Int16Array<ArrayBuffer>;
  toSorted(compareFn?: (a: number, b: number) => number): Int16Array<ArrayBuffer>;
  toString(): string;
  values(): ArrayIterator<number>;
  with(index: number, value: number): Int16Array<ArrayBuffer>;
  [Symbol.iterator](): ArrayIterator<number>;
  [index: number]: number;
}
interface Int16ArrayConstructor {
  readonly prototype: Int16Array<ArrayBufferLike>;
  new (): Int16Array<ArrayBuffer>;
  new (elements: Iterable<number>): Int16Array<ArrayBuffer>;
  new (length: number): Int16Array<ArrayBuffer>;
  new (array: ArrayLike<number>): Int16Array<ArrayBuffer>;
  new <TArrayBuffer extends ArrayBufferLike = ArrayBuffer>(buffer: TArrayBuffer, byteOffset?: number, length?: number): Int16Array<TArrayBuffer>;
  new (buffer: ArrayBuffer, byteOffset?: number, length?: number): Int16Array<ArrayBuffer>;
  new (array: ArrayLike<number> | ArrayBuffer): Int16Array<ArrayBuffer>;
  readonly BYTES_PER_ELEMENT: number;
  of(...items: number[]): Int16Array<ArrayBuffer>;
  from(elements: Iterable<number>): Int16Array<ArrayBuffer>;
  from<T>(elements: Iterable<T>, mapfn?: (v: T, k: number) => number, thisArg?: any): Int16Array<ArrayBuffer>;
  from(arrayLike: ArrayLike<number>): Int16Array<ArrayBuffer>;
  from<T>(arrayLike: ArrayLike<T>, mapfn?: (v: T, k: number) => number, thisArg?: any): Int16Array<ArrayBuffer>;
}
declare var Int16Array: Int16ArrayConstructor;

interface Uint16Array<TArrayBuffer extends ArrayBufferLike = ArrayBufferLike> {
  readonly [Symbol.toStringTag]: "Uint16Array";
  readonly BYTES_PER_ELEMENT: number;
  readonly buffer: TArrayBuffer;
  readonly byteLength: number;
  readonly byteOffset: number;
  readonly length: number;
  at(index: number): number | undefined;
  copyWithin(target: number, start: number, end?: number): Uint16Array<TArrayBuffer>;
  entries(): ArrayIterator<[number, number]>;
  every(predicate: (value: number, index: number, array: Uint16Array<TArrayBuffer>) => unknown, thisArg?: any): boolean;
  fill(value: number, start?: number, end?: number): Uint16Array<TArrayBuffer>;
  filter(predicate: (value: number, index: number, array: Uint16Array<TArrayBuffer>) => any, thisArg?: any): Uint16Array<ArrayBuffer>;
  find(predicate: (value: number, index: number, obj: Uint16Array<TArrayBuffer>) => boolean, thisArg?: any): number | undefined;
  findIndex(predicate: (value: number, index: number, obj: Uint16Array<TArrayBuffer>) => boolean, thisArg?: any): number;
  findLast<S extends number>(predicate: (value: number, index: number, array: Uint16Array<TArrayBuffer>) => value is S, thisArg?: any): S | undefined;
  findLast(predicate: (value: number, index: number, array: Uint16Array<TArrayBuffer>) => unknown, thisArg?: any): number | undefined;
  findLastIndex(predicate: (value: number, index: number, array: Uint16Array<TArrayBuffer>) => unknown, thisArg?: any): number;
  forEach(callbackfn: (value: number, index: number, array: Uint16Array<TArrayBuffer>) => void, thisArg?: any): void;
  includes(searchElement: number, fromIndex?: number): boolean;
  indexOf(searchElement: number, fromIndex?: number): number;
  join(separator?: string): string;
  keys(): ArrayIterator<number>;
  lastIndexOf(searchElement: number, fromIndex?: number): number;
  map(callbackfn: (value: number, index: number, array: Uint16Array<TArrayBuffer>) => number, thisArg?: any): Uint16Array<ArrayBuffer>;
  reduce(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Uint16Array<TArrayBuffer>) => number): number;
  reduce(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Uint16Array<TArrayBuffer>) => number, initialValue: number): number;
  reduce<U>(callbackfn: (previousValue: U, currentValue: number, currentIndex: number, array: Uint16Array<TArrayBuffer>) => U, initialValue: U): U;
  reduceRight(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Uint16Array<TArrayBuffer>) => number): number;
  reduceRight(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Uint16Array<TArrayBuffer>) => number, initialValue: number): number;
  reduceRight<U>(callbackfn: (previousValue: U, currentValue: number, currentIndex: number, array: Uint16Array<TArrayBuffer>) => U, initialValue: U): U;
  reverse(): Uint16Array<TArrayBuffer>;
  set(array: ArrayLike<number>, offset?: number): void;
  slice(start?: number, end?: number): Uint16Array<ArrayBuffer>;
  some(predicate: (value: number, index: number, array: Uint16Array<TArrayBuffer>) => unknown, thisArg?: any): boolean;
  sort(compareFn?: (a: number, b: number) => number): Uint16Array<TArrayBuffer>;
  subarray(begin?: number, end?: number): Uint16Array<TArrayBuffer>;
  toLocaleString(): string;
  toLocaleString(locales: string | string[], options?: Intl$NumberFormatOptions): string;
  toReversed(): Uint16Array<ArrayBuffer>;
  toSorted(compareFn?: (a: number, b: number) => number): Uint16Array<ArrayBuffer>;
  toString(): string;
  values(): ArrayIterator<number>;
  with(index: number, value: number): Uint16Array<ArrayBuffer>;
  [Symbol.iterator](): ArrayIterator<number>;
  [index: number]: number;
}
interface Uint16ArrayConstructor {
  readonly prototype: Uint16Array<ArrayBufferLike>;
  new (): Uint16Array<ArrayBuffer>;
  new (elements: Iterable<number>): Uint16Array<ArrayBuffer>;
  new (length: number): Uint16Array<ArrayBuffer>;
  new (array: ArrayLike<number>): Uint16Array<ArrayBuffer>;
  new <TArrayBuffer extends ArrayBufferLike = ArrayBuffer>(buffer: TArrayBuffer, byteOffset?: number, length?: number): Uint16Array<TArrayBuffer>;
  new (buffer: ArrayBuffer, byteOffset?: number, length?: number): Uint16Array<ArrayBuffer>;
  new (array: ArrayLike<number> | ArrayBuffer): Uint16Array<ArrayBuffer>;
  readonly BYTES_PER_ELEMENT: number;
  of(...items: number[]): Uint16Array<ArrayBuffer>;
  from(elements: Iterable<number>): Uint16Array<ArrayBuffer>;
  from<T>(elements: Iterable<T>, mapfn?: (v: T, k: number) => number, thisArg?: any): Uint16Array<ArrayBuffer>;
  from(arrayLike: ArrayLike<number>): Uint16Array<ArrayBuffer>;
  from<T>(arrayLike: ArrayLike<T>, mapfn?: (v: T, k: number) => number, thisArg?: any): Uint16Array<ArrayBuffer>;
}
declare var Uint16Array: Uint16ArrayConstructor;

interface Int32Array<TArrayBuffer extends ArrayBufferLike = ArrayBufferLike> {
  readonly [Symbol.toStringTag]: "Int32Array";
  readonly BYTES_PER_ELEMENT: number;
  readonly buffer: TArrayBuffer;
  readonly byteLength: number;
  readonly byteOffset: number;
  readonly length: number;
  at(index: number): number | undefined;
  copyWithin(target: number, start: number, end?: number): Int32Array<TArrayBuffer>;
  entries(): ArrayIterator<[number, number]>;
  every(predicate: (value: number, index: number, array: Int32Array<TArrayBuffer>) => unknown, thisArg?: any): boolean;
  fill(value: number, start?: number, end?: number): Int32Array<TArrayBuffer>;
  filter(predicate: (value: number, index: number, array: Int32Array<TArrayBuffer>) => any, thisArg?: any): Int32Array<ArrayBuffer>;
  find(predicate: (value: number, index: number, obj: Int32Array<TArrayBuffer>) => boolean, thisArg?: any): number | undefined;
  findIndex(predicate: (value: number, index: number, obj: Int32Array<TArrayBuffer>) => boolean, thisArg?: any): number;
  findLast<S extends number>(predicate: (value: number, index: number, array: Int32Array<TArrayBuffer>) => value is S, thisArg?: any): S | undefined;
  findLast(predicate: (value: number, index: number, array: Int32Array<TArrayBuffer>) => unknown, thisArg?: any): number | undefined;
  findLastIndex(predicate: (value: number, index: number, array: Int32Array<TArrayBuffer>) => unknown, thisArg?: any): number;
  forEach(callbackfn: (value: number, index: number, array: Int32Array<TArrayBuffer>) => void, thisArg?: any): void;
  includes(searchElement: number, fromIndex?: number): boolean;
  indexOf(searchElement: number, fromIndex?: number): number;
  join(separator?: string): string;
  keys(): ArrayIterator<number>;
  lastIndexOf(searchElement: number, fromIndex?: number): number;
  map(callbackfn: (value: number, index: number, array: Int32Array<TArrayBuffer>) => number, thisArg?: any): Int32Array<ArrayBuffer>;
  reduce(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Int32Array<TArrayBuffer>) => number): number;
  reduce(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Int32Array<TArrayBuffer>) => number, initialValue: number): number;
  reduce<U>(callbackfn: (previousValue: U, currentValue: number, currentIndex: number, array: Int32Array<TArrayBuffer>) => U, initialValue: U): U;
  reduceRight(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Int32Array<TArrayBuffer>) => number): number;
  reduceRight(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Int32Array<TArrayBuffer>) => number, initialValue: number): number;
  reduceRight<U>(callbackfn: (previousValue: U, currentValue: number, currentIndex: number, array: Int32Array<TArrayBuffer>) => U, initialValue: U): U;
  reverse(): Int32Array<TArrayBuffer>;
  set(array: ArrayLike<number>, offset?: number): void;
  slice(start?: number, end?: number): Int32Array<ArrayBuffer>;
  some(predicate: (value: number, index: number, array: Int32Array<TArrayBuffer>) => unknown, thisArg?: any): boolean;
  sort(compareFn?: (a: number, b: number) => number): Int32Array<TArrayBuffer>;
  subarray(begin?: number, end?: number): Int32Array<TArrayBuffer>;
  toLocaleString(): string;
  toLocaleString(locales: string | string[], options?: Intl$NumberFormatOptions): string;
  toReversed(): Int32Array<ArrayBuffer>;
  toSorted(compareFn?: (a: number, b: number) => number): Int32Array<ArrayBuffer>;
  toString(): string;
  values(): ArrayIterator<number>;
  with(index: number, value: number): Int32Array<ArrayBuffer>;
  [Symbol.iterator](): ArrayIterator<number>;
  [index: number]: number;
}
interface Int32ArrayConstructor {
  readonly prototype: Int32Array<ArrayBufferLike>;
  new (): Int32Array<ArrayBuffer>;
  new (elements: Iterable<number>): Int32Array<ArrayBuffer>;
  new (length: number): Int32Array<ArrayBuffer>;
  new (array: ArrayLike<number>): Int32Array<ArrayBuffer>;
  new <TArrayBuffer extends ArrayBufferLike = ArrayBuffer>(buffer: TArrayBuffer, byteOffset?: number, length?: number): Int32Array<TArrayBuffer>;
  new (buffer: ArrayBuffer, byteOffset?: number, length?: number): Int32Array<ArrayBuffer>;
  new (array: ArrayLike<number> | ArrayBuffer): Int32Array<ArrayBuffer>;
  readonly BYTES_PER_ELEMENT: number;
  of(...items: number[]): Int32Array<ArrayBuffer>;
  from(elements: Iterable<number>): Int32Array<ArrayBuffer>;
  from<T>(elements: Iterable<T>, mapfn?: (v: T, k: number) => number, thisArg?: any): Int32Array<ArrayBuffer>;
  from(arrayLike: ArrayLike<number>): Int32Array<ArrayBuffer>;
  from<T>(arrayLike: ArrayLike<T>, mapfn?: (v: T, k: number) => number, thisArg?: any): Int32Array<ArrayBuffer>;
}
declare var Int32Array: Int32ArrayConstructor;

interface Uint32Array<TArrayBuffer extends ArrayBufferLike = ArrayBufferLike> {
  readonly [Symbol.toStringTag]: "Uint32Array";
  readonly BYTES_PER_ELEMENT: number;
  readonly buffer: TArrayBuffer;
  readonly byteLength: number;
  readonly byteOffset: number;
  readonly length: number;
  at(index: number): number | undefined;
  copyWithin(target: number, start: number, end?: number): Uint32Array<TArrayBuffer>;
  entries(): ArrayIterator<[number, number]>;
  every(predicate: (value: number, index: number, array: Uint32Array<TArrayBuffer>) => unknown, thisArg?: any): boolean;
  fill(value: number, start?: number, end?: number): Uint32Array<TArrayBuffer>;
  filter(predicate: (value: number, index: number, array: Uint32Array<TArrayBuffer>) => any, thisArg?: any): Uint32Array<ArrayBuffer>;
  find(predicate: (value: number, index: number, obj: Uint32Array<TArrayBuffer>) => boolean, thisArg?: any): number | undefined;
  findIndex(predicate: (value: number, index: number, obj: Uint32Array<TArrayBuffer>) => boolean, thisArg?: any): number;
  findLast<S extends number>(predicate: (value: number, index: number, array: Uint32Array<TArrayBuffer>) => value is S, thisArg?: any): S | undefined;
  findLast(predicate: (value: number, index: number, array: Uint32Array<TArrayBuffer>) => unknown, thisArg?: any): number | undefined;
  findLastIndex(predicate: (value: number, index: number, array: Uint32Array<TArrayBuffer>) => unknown, thisArg?: any): number;
  forEach(callbackfn: (value: number, index: number, array: Uint32Array<TArrayBuffer>) => void, thisArg?: any): void;
  includes(searchElement: number, fromIndex?: number): boolean;
  indexOf(searchElement: number, fromIndex?: number): number;
  join(separator?: string): string;
  keys(): ArrayIterator<number>;
  lastIndexOf(searchElement: number, fromIndex?: number): number;
  map(callbackfn: (value: number, index: number, array: Uint32Array<TArrayBuffer>) => number, thisArg?: any): Uint32Array<ArrayBuffer>;
  reduce(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Uint32Array<TArrayBuffer>) => number): number;
  reduce(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Uint32Array<TArrayBuffer>) => number, initialValue: number): number;
  reduce<U>(callbackfn: (previousValue: U, currentValue: number, currentIndex: number, array: Uint32Array<TArrayBuffer>) => U, initialValue: U): U;
  reduceRight(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Uint32Array<TArrayBuffer>) => number): number;
  reduceRight(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Uint32Array<TArrayBuffer>) => number, initialValue: number): number;
  reduceRight<U>(callbackfn: (previousValue: U, currentValue: number, currentIndex: number, array: Uint32Array<TArrayBuffer>) => U, initialValue: U): U;
  reverse(): Uint32Array<TArrayBuffer>;
  set(array: ArrayLike<number>, offset?: number): void;
  slice(start?: number, end?: number): Uint32Array<ArrayBuffer>;
  some(predicate: (value: number, index: number, array: Uint32Array<TArrayBuffer>) => unknown, thisArg?: any): boolean;
  sort(compareFn?: (a: number, b: number) => number): Uint32Array<TArrayBuffer>;
  subarray(begin?: number, end?: number): Uint32Array<TArrayBuffer>;
  toLocaleString(): string;
  toLocaleString(locales: string | string[], options?: Intl$NumberFormatOptions): string;
  toReversed(): Uint32Array<ArrayBuffer>;
  toSorted(compareFn?: (a: number, b: number) => number): Uint32Array<ArrayBuffer>;
  toString(): string;
  values(): ArrayIterator<number>;
  with(index: number, value: number): Uint32Array<ArrayBuffer>;
  [Symbol.iterator](): ArrayIterator<number>;
  [index: number]: number;
}
interface Uint32ArrayConstructor {
  readonly prototype: Uint32Array<ArrayBufferLike>;
  new (): Uint32Array<ArrayBuffer>;
  new (elements: Iterable<number>): Uint32Array<ArrayBuffer>;
  new (length: number): Uint32Array<ArrayBuffer>;
  new (array: ArrayLike<number>): Uint32Array<ArrayBuffer>;
  new <TArrayBuffer extends ArrayBufferLike = ArrayBuffer>(buffer: TArrayBuffer, byteOffset?: number, length?: number): Uint32Array<TArrayBuffer>;
  new (buffer: ArrayBuffer, byteOffset?: number, length?: number): Uint32Array<ArrayBuffer>;
  new (array: ArrayLike<number> | ArrayBuffer): Uint32Array<ArrayBuffer>;
  readonly BYTES_PER_ELEMENT: number;
  of(...items: number[]): Uint32Array<ArrayBuffer>;
  from(elements: Iterable<number>): Uint32Array<ArrayBuffer>;
  from<T>(elements: Iterable<T>, mapfn?: (v: T, k: number) => number, thisArg?: any): Uint32Array<ArrayBuffer>;
  from(arrayLike: ArrayLike<number>): Uint32Array<ArrayBuffer>;
  from<T>(arrayLike: ArrayLike<T>, mapfn?: (v: T, k: number) => number, thisArg?: any): Uint32Array<ArrayBuffer>;
}
declare var Uint32Array: Uint32ArrayConstructor;

interface Float16Array<TArrayBuffer extends ArrayBufferLike = ArrayBufferLike> {
  readonly [Symbol.toStringTag]: "Float16Array";
  readonly BYTES_PER_ELEMENT: number;
  readonly buffer: TArrayBuffer;
  readonly byteLength: number;
  readonly byteOffset: number;
  readonly length: number;
  at(index: number): number | undefined;
  copyWithin(target: number, start: number, end?: number): Float16Array<TArrayBuffer>;
  entries(): ArrayIterator<[number, number]>;
  every(predicate: (value: number, index: number, array: Float16Array<TArrayBuffer>) => unknown, thisArg?: any): boolean;
  fill(value: number, start?: number, end?: number): Float16Array<TArrayBuffer>;
  filter(predicate: (value: number, index: number, array: Float16Array<TArrayBuffer>) => any, thisArg?: any): Float16Array<ArrayBuffer>;
  find(predicate: (value: number, index: number, obj: Float16Array<TArrayBuffer>) => boolean, thisArg?: any): number | undefined;
  findIndex(predicate: (value: number, index: number, obj: Float16Array<TArrayBuffer>) => boolean, thisArg?: any): number;
  findLast<S extends number>(predicate: (value: number, index: number, array: Float16Array<TArrayBuffer>) => value is S, thisArg?: any): S | undefined;
  findLast(predicate: (value: number, index: number, array: Float16Array<TArrayBuffer>) => unknown, thisArg?: any): number | undefined;
  findLastIndex(predicate: (value: number, index: number, array: Float16Array<TArrayBuffer>) => unknown, thisArg?: any): number;
  forEach(callbackfn: (value: number, index: number, array: Float16Array<TArrayBuffer>) => void, thisArg?: any): void;
  includes(searchElement: number, fromIndex?: number): boolean;
  indexOf(searchElement: number, fromIndex?: number): number;
  join(separator?: string): string;
  keys(): ArrayIterator<number>;
  lastIndexOf(searchElement: number, fromIndex?: number): number;
  map(callbackfn: (value: number, index: number, array: Float16Array<TArrayBuffer>) => number, thisArg?: any): Float16Array<ArrayBuffer>;
  reduce(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Float16Array<TArrayBuffer>) => number): number;
  reduce(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Float16Array<TArrayBuffer>) => number, initialValue: number): number;
  reduce<U>(callbackfn: (previousValue: U, currentValue: number, currentIndex: number, array: Float16Array<TArrayBuffer>) => U, initialValue: U): U;
  reduceRight(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Float16Array<TArrayBuffer>) => number): number;
  reduceRight(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Float16Array<TArrayBuffer>) => number, initialValue: number): number;
  reduceRight<U>(callbackfn: (previousValue: U, currentValue: number, currentIndex: number, array: Float16Array<TArrayBuffer>) => U, initialValue: U): U;
  reverse(): Float16Array<TArrayBuffer>;
  set(array: ArrayLike<number>, offset?: number): void;
  slice(start?: number, end?: number): Float16Array<ArrayBuffer>;
  some(predicate: (value: number, index: number, array: Float16Array<TArrayBuffer>) => unknown, thisArg?: any): boolean;
  sort(compareFn?: (a: number, b: number) => number): Float16Array<TArrayBuffer>;
  subarray(begin?: number, end?: number): Float16Array<TArrayBuffer>;
  toLocaleString(): string;
  toLocaleString(locales: string | string[], options?: Intl$NumberFormatOptions): string;
  toReversed(): Float16Array<ArrayBuffer>;
  toSorted(compareFn?: (a: number, b: number) => number): Float16Array<ArrayBuffer>;
  toString(): string;
  values(): ArrayIterator<number>;
  with(index: number, value: number): Float16Array<ArrayBuffer>;
  [Symbol.iterator](): ArrayIterator<number>;
  [index: number]: number;
}
interface Float16ArrayConstructor {
  readonly prototype: Float16Array<ArrayBufferLike>;
  new (length?: number): Float16Array<ArrayBuffer>;
  new (array: ArrayLike<number> | Iterable<number>): Float16Array<ArrayBuffer>;
  new <TArrayBuffer extends ArrayBufferLike = ArrayBuffer>(buffer: TArrayBuffer, byteOffset?: number, length?: number): Float16Array<TArrayBuffer>;
  new (buffer: ArrayBuffer, byteOffset?: number, length?: number): Float16Array<ArrayBuffer>;
  new (array: ArrayLike<number> | ArrayBuffer): Float16Array<ArrayBuffer>;
  readonly BYTES_PER_ELEMENT: number;
  of(...items: number[]): Float16Array<ArrayBuffer>;
  from(arrayLike: ArrayLike<number>): Float16Array<ArrayBuffer>;
  from<T>(arrayLike: ArrayLike<T>, mapfn?: (v: T, k: number) => number, thisArg?: any): Float16Array<ArrayBuffer>;
  from(elements: Iterable<number>): Float16Array<ArrayBuffer>;
  from<T>(elements: Iterable<T>, mapfn?: (v: T, k: number) => number, thisArg?: any): Float16Array<ArrayBuffer>;
}
declare var Float16Array: Float16ArrayConstructor;
interface Float32Array<TArrayBuffer extends ArrayBufferLike = ArrayBufferLike> {
  readonly [Symbol.toStringTag]: "Float32Array";
  readonly BYTES_PER_ELEMENT: number;
  readonly buffer: TArrayBuffer;
  readonly byteLength: number;
  readonly byteOffset: number;
  readonly length: number;
  at(index: number): number | undefined;
  copyWithin(target: number, start: number, end?: number): Float32Array<TArrayBuffer>;
  entries(): ArrayIterator<[number, number]>;
  every(predicate: (value: number, index: number, array: Float32Array<TArrayBuffer>) => unknown, thisArg?: any): boolean;
  fill(value: number, start?: number, end?: number): Float32Array<TArrayBuffer>;
  filter(predicate: (value: number, index: number, array: Float32Array<TArrayBuffer>) => any, thisArg?: any): Float32Array<ArrayBuffer>;
  find(predicate: (value: number, index: number, obj: Float32Array<TArrayBuffer>) => boolean, thisArg?: any): number | undefined;
  findIndex(predicate: (value: number, index: number, obj: Float32Array<TArrayBuffer>) => boolean, thisArg?: any): number;
  findLast<S extends number>(predicate: (value: number, index: number, array: Float32Array<TArrayBuffer>) => value is S, thisArg?: any): S | undefined;
  findLast(predicate: (value: number, index: number, array: Float32Array<TArrayBuffer>) => unknown, thisArg?: any): number | undefined;
  findLastIndex(predicate: (value: number, index: number, array: Float32Array<TArrayBuffer>) => unknown, thisArg?: any): number;
  forEach(callbackfn: (value: number, index: number, array: Float32Array<TArrayBuffer>) => void, thisArg?: any): void;
  includes(searchElement: number, fromIndex?: number): boolean;
  indexOf(searchElement: number, fromIndex?: number): number;
  join(separator?: string): string;
  keys(): ArrayIterator<number>;
  lastIndexOf(searchElement: number, fromIndex?: number): number;
  map(callbackfn: (value: number, index: number, array: Float32Array<TArrayBuffer>) => number, thisArg?: any): Float32Array<ArrayBuffer>;
  reduce(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Float32Array<TArrayBuffer>) => number): number;
  reduce(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Float32Array<TArrayBuffer>) => number, initialValue: number): number;
  reduce<U>(callbackfn: (previousValue: U, currentValue: number, currentIndex: number, array: Float32Array<TArrayBuffer>) => U, initialValue: U): U;
  reduceRight(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Float32Array<TArrayBuffer>) => number): number;
  reduceRight(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Float32Array<TArrayBuffer>) => number, initialValue: number): number;
  reduceRight<U>(callbackfn: (previousValue: U, currentValue: number, currentIndex: number, array: Float32Array<TArrayBuffer>) => U, initialValue: U): U;
  reverse(): Float32Array<TArrayBuffer>;
  set(array: ArrayLike<number>, offset?: number): void;
  slice(start?: number, end?: number): Float32Array<ArrayBuffer>;
  some(predicate: (value: number, index: number, array: Float32Array<TArrayBuffer>) => unknown, thisArg?: any): boolean;
  sort(compareFn?: (a: number, b: number) => number): Float32Array<TArrayBuffer>;
  subarray(begin?: number, end?: number): Float32Array<TArrayBuffer>;
  toLocaleString(): string;
  toLocaleString(locales: string | string[], options?: Intl$NumberFormatOptions): string;
  toReversed(): Float32Array<ArrayBuffer>;
  toSorted(compareFn?: (a: number, b: number) => number): Float32Array<ArrayBuffer>;
  toString(): string;
  values(): ArrayIterator<number>;
  with(index: number, value: number): Float32Array<ArrayBuffer>;
  [Symbol.iterator](): ArrayIterator<number>;
  [index: number]: number;
}
interface Float32ArrayConstructor {
  readonly prototype: Float32Array<ArrayBufferLike>;
  new (): Float32Array<ArrayBuffer>;
  new (elements: Iterable<number>): Float32Array<ArrayBuffer>;
  new (length: number): Float32Array<ArrayBuffer>;
  new (array: ArrayLike<number>): Float32Array<ArrayBuffer>;
  new <TArrayBuffer extends ArrayBufferLike = ArrayBuffer>(buffer: TArrayBuffer, byteOffset?: number, length?: number): Float32Array<TArrayBuffer>;
  new (buffer: ArrayBuffer, byteOffset?: number, length?: number): Float32Array<ArrayBuffer>;
  new (array: ArrayLike<number> | ArrayBuffer): Float32Array<ArrayBuffer>;
  readonly BYTES_PER_ELEMENT: number;
  of(...items: number[]): Float32Array<ArrayBuffer>;
  from(elements: Iterable<number>): Float32Array<ArrayBuffer>;
  from<T>(elements: Iterable<T>, mapfn?: (v: T, k: number) => number, thisArg?: any): Float32Array<ArrayBuffer>;
  from(arrayLike: ArrayLike<number>): Float32Array<ArrayBuffer>;
  from<T>(arrayLike: ArrayLike<T>, mapfn?: (v: T, k: number) => number, thisArg?: any): Float32Array<ArrayBuffer>;
}
declare var Float32Array: Float32ArrayConstructor;

interface Float64Array<TArrayBuffer extends ArrayBufferLike = ArrayBufferLike> {
  readonly [Symbol.toStringTag]: "Float64Array";
  readonly BYTES_PER_ELEMENT: number;
  readonly buffer: TArrayBuffer;
  readonly byteLength: number;
  readonly byteOffset: number;
  readonly length: number;
  at(index: number): number | undefined;
  copyWithin(target: number, start: number, end?: number): Float64Array<TArrayBuffer>;
  entries(): ArrayIterator<[number, number]>;
  every(predicate: (value: number, index: number, array: Float64Array<TArrayBuffer>) => unknown, thisArg?: any): boolean;
  fill(value: number, start?: number, end?: number): Float64Array<TArrayBuffer>;
  filter(predicate: (value: number, index: number, array: Float64Array<TArrayBuffer>) => any, thisArg?: any): Float64Array<ArrayBuffer>;
  find(predicate: (value: number, index: number, obj: Float64Array<TArrayBuffer>) => boolean, thisArg?: any): number | undefined;
  findIndex(predicate: (value: number, index: number, obj: Float64Array<TArrayBuffer>) => boolean, thisArg?: any): number;
  findLast<S extends number>(predicate: (value: number, index: number, array: Float64Array<TArrayBuffer>) => value is S, thisArg?: any): S | undefined;
  findLast(predicate: (value: number, index: number, array: Float64Array<TArrayBuffer>) => unknown, thisArg?: any): number | undefined;
  findLastIndex(predicate: (value: number, index: number, array: Float64Array<TArrayBuffer>) => unknown, thisArg?: any): number;
  forEach(callbackfn: (value: number, index: number, array: Float64Array<TArrayBuffer>) => void, thisArg?: any): void;
  includes(searchElement: number, fromIndex?: number): boolean;
  indexOf(searchElement: number, fromIndex?: number): number;
  join(separator?: string): string;
  keys(): ArrayIterator<number>;
  lastIndexOf(searchElement: number, fromIndex?: number): number;
  map(callbackfn: (value: number, index: number, array: Float64Array<TArrayBuffer>) => number, thisArg?: any): Float64Array<ArrayBuffer>;
  reduce(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Float64Array<TArrayBuffer>) => number): number;
  reduce(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Float64Array<TArrayBuffer>) => number, initialValue: number): number;
  reduce<U>(callbackfn: (previousValue: U, currentValue: number, currentIndex: number, array: Float64Array<TArrayBuffer>) => U, initialValue: U): U;
  reduceRight(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Float64Array<TArrayBuffer>) => number): number;
  reduceRight(callbackfn: (previousValue: number, currentValue: number, currentIndex: number, array: Float64Array<TArrayBuffer>) => number, initialValue: number): number;
  reduceRight<U>(callbackfn: (previousValue: U, currentValue: number, currentIndex: number, array: Float64Array<TArrayBuffer>) => U, initialValue: U): U;
  reverse(): Float64Array<TArrayBuffer>;
  set(array: ArrayLike<number>, offset?: number): void;
  slice(start?: number, end?: number): Float64Array<ArrayBuffer>;
  some(predicate: (value: number, index: number, array: Float64Array<TArrayBuffer>) => unknown, thisArg?: any): boolean;
  sort(compareFn?: (a: number, b: number) => number): Float64Array<TArrayBuffer>;
  subarray(begin?: number, end?: number): Float64Array<TArrayBuffer>;
  toLocaleString(): string;
  toLocaleString(locales: string | string[], options?: Intl$NumberFormatOptions): string;
  toReversed(): Float64Array<ArrayBuffer>;
  toSorted(compareFn?: (a: number, b: number) => number): Float64Array<ArrayBuffer>;
  toString(): string;
  values(): ArrayIterator<number>;
  with(index: number, value: number): Float64Array<ArrayBuffer>;
  [Symbol.iterator](): ArrayIterator<number>;
  [index: number]: number;
}
interface Float64ArrayConstructor {
  readonly prototype: Float64Array<ArrayBufferLike>;
  new (): Float64Array<ArrayBuffer>;
  new (elements: Iterable<number>): Float64Array<ArrayBuffer>;
  new (length: number): Float64Array<ArrayBuffer>;
  new (array: ArrayLike<number>): Float64Array<ArrayBuffer>;
  new <TArrayBuffer extends ArrayBufferLike = ArrayBuffer>(buffer: TArrayBuffer, byteOffset?: number, length?: number): Float64Array<TArrayBuffer>;
  new (buffer: ArrayBuffer, byteOffset?: number, length?: number): Float64Array<ArrayBuffer>;
  new (array: ArrayLike<number> | ArrayBuffer): Float64Array<ArrayBuffer>;
  readonly BYTES_PER_ELEMENT: number;
  of(...items: number[]): Float64Array<ArrayBuffer>;
  from(elements: Iterable<number>): Float64Array<ArrayBuffer>;
  from<T>(elements: Iterable<T>, mapfn?: (v: T, k: number) => number, thisArg?: any): Float64Array<ArrayBuffer>;
  from(arrayLike: ArrayLike<number>): Float64Array<ArrayBuffer>;
  from<T>(arrayLike: ArrayLike<T>, mapfn?: (v: T, k: number) => number, thisArg?: any): Float64Array<ArrayBuffer>;
}
declare var Float64Array: Float64ArrayConstructor;

interface BigInt64Array<TArrayBuffer extends ArrayBufferLike = ArrayBufferLike> {
  readonly [Symbol.toStringTag]: "BigInt64Array";
  readonly BYTES_PER_ELEMENT: number;
  readonly buffer: TArrayBuffer;
  readonly byteLength: number;
  readonly byteOffset: number;
  readonly length: number;
  at(index: number): bigint | undefined;
  copyWithin(target: number, start: number, end?: number): BigInt64Array<TArrayBuffer>;
  entries(): ArrayIterator<[number, bigint]>;
  every(predicate: (value: bigint, index: number, array: BigInt64Array<TArrayBuffer>) => boolean, thisArg?: any): boolean;
  fill(value: bigint, start?: number, end?: number): BigInt64Array<TArrayBuffer>;
  filter(predicate: (value: bigint, index: number, array: BigInt64Array<TArrayBuffer>) => any, thisArg?: any): BigInt64Array<ArrayBuffer>;
  find(predicate: (value: bigint, index: number, obj: BigInt64Array<TArrayBuffer>) => boolean, thisArg?: any): bigint | undefined;
  findIndex(predicate: (value: bigint, index: number, obj: BigInt64Array<TArrayBuffer>) => boolean, thisArg?: any): number;
  findLast<S extends bigint>(predicate: (value: bigint, index: number, array: BigInt64Array<TArrayBuffer>) => value is S, thisArg?: any): S | undefined;
  findLast(predicate: (value: bigint, index: number, array: BigInt64Array<TArrayBuffer>) => unknown, thisArg?: any): bigint | undefined;
  findLastIndex(predicate: (value: bigint, index: number, array: BigInt64Array<TArrayBuffer>) => unknown, thisArg?: any): number;
  forEach(callbackfn: (value: bigint, index: number, array: BigInt64Array<TArrayBuffer>) => void, thisArg?: any): void;
  includes(searchElement: bigint, fromIndex?: number): boolean;
  indexOf(searchElement: bigint, fromIndex?: number): number;
  join(separator?: string): string;
  keys(): ArrayIterator<number>;
  lastIndexOf(searchElement: bigint, fromIndex?: number): number;
  map(callbackfn: (value: bigint, index: number, array: BigInt64Array<TArrayBuffer>) => bigint, thisArg?: any): BigInt64Array<ArrayBuffer>;
  reduce(callbackfn: (previousValue: bigint, currentValue: bigint, currentIndex: number, array: BigInt64Array<TArrayBuffer>) => bigint): bigint;
  reduce<U>(callbackfn: (previousValue: U, currentValue: bigint, currentIndex: number, array: BigInt64Array<TArrayBuffer>) => U, initialValue: U): U;
  reduceRight(callbackfn: (previousValue: bigint, currentValue: bigint, currentIndex: number, array: BigInt64Array<TArrayBuffer>) => bigint): bigint;
  reduceRight<U>(callbackfn: (previousValue: U, currentValue: bigint, currentIndex: number, array: BigInt64Array<TArrayBuffer>) => U, initialValue: U): U;
  reverse(): BigInt64Array<TArrayBuffer>;
  set(array: ArrayLike<bigint>, offset?: number): void;
  slice(start?: number, end?: number): BigInt64Array<ArrayBuffer>;
  some(predicate: (value: bigint, index: number, array: BigInt64Array<TArrayBuffer>) => boolean, thisArg?: any): boolean;
  sort(compareFn?: (a: bigint, b: bigint) => number | bigint): BigInt64Array<TArrayBuffer>;
  subarray(begin?: number, end?: number): BigInt64Array<TArrayBuffer>;
  toLocaleString(): string;
  toLocaleString(locales: string | string[], options?: Intl$NumberFormatOptions): string;
  toReversed(): BigInt64Array<ArrayBuffer>;
  toSorted(compareFn?: (a: bigint, b: bigint) => number): BigInt64Array<ArrayBuffer>;
  toString(): string;
  values(): ArrayIterator<bigint>;
  with(index: number, value: bigint): BigInt64Array<ArrayBuffer>;
  [Symbol.iterator](): ArrayIterator<bigint>;
  [index: number]: bigint;
}
interface BigInt64ArrayConstructor {
  readonly prototype: BigInt64Array<ArrayBufferLike>;
  new (length?: number): BigInt64Array<ArrayBuffer>;
  new (array: ArrayLike<bigint> | Iterable<bigint>): BigInt64Array<ArrayBuffer>;
  new <TArrayBuffer extends ArrayBufferLike = ArrayBuffer>(buffer: TArrayBuffer, byteOffset?: number, length?: number): BigInt64Array<TArrayBuffer>;
  new (buffer: ArrayBuffer, byteOffset?: number, length?: number): BigInt64Array<ArrayBuffer>;
  new (array: ArrayLike<bigint> | ArrayBuffer): BigInt64Array<ArrayBuffer>;
  readonly BYTES_PER_ELEMENT: number;
  of(...items: bigint[]): BigInt64Array<ArrayBuffer>;
  from(arrayLike: ArrayLike<bigint>): BigInt64Array<ArrayBuffer>;
  from<U>(arrayLike: ArrayLike<U>, mapfn: (v: U, k: number) => bigint, thisArg?: any): BigInt64Array<ArrayBuffer>;
  from(elements: Iterable<bigint>): BigInt64Array<ArrayBuffer>;
  from<T>(elements: Iterable<T>, mapfn?: (v: T, k: number) => bigint, thisArg?: any): BigInt64Array<ArrayBuffer>;
}
declare var BigInt64Array: BigInt64ArrayConstructor;

interface BigUint64Array<TArrayBuffer extends ArrayBufferLike = ArrayBufferLike> {
  readonly [Symbol.toStringTag]: "BigUint64Array";
  readonly BYTES_PER_ELEMENT: number;
  readonly buffer: TArrayBuffer;
  readonly byteLength: number;
  readonly byteOffset: number;
  readonly length: number;
  at(index: number): bigint | undefined;
  copyWithin(target: number, start: number, end?: number): BigUint64Array<TArrayBuffer>;
  entries(): ArrayIterator<[number, bigint]>;
  every(predicate: (value: bigint, index: number, array: BigUint64Array<TArrayBuffer>) => boolean, thisArg?: any): boolean;
  fill(value: bigint, start?: number, end?: number): BigUint64Array<TArrayBuffer>;
  filter(predicate: (value: bigint, index: number, array: BigUint64Array<TArrayBuffer>) => any, thisArg?: any): BigUint64Array<ArrayBuffer>;
  find(predicate: (value: bigint, index: number, obj: BigUint64Array<TArrayBuffer>) => boolean, thisArg?: any): bigint | undefined;
  findIndex(predicate: (value: bigint, index: number, obj: BigUint64Array<TArrayBuffer>) => boolean, thisArg?: any): number;
  findLast<S extends bigint>(predicate: (value: bigint, index: number, array: BigUint64Array<TArrayBuffer>) => value is S, thisArg?: any): S | undefined;
  findLast(predicate: (value: bigint, index: number, array: BigUint64Array<TArrayBuffer>) => unknown, thisArg?: any): bigint | undefined;
  findLastIndex(predicate: (value: bigint, index: number, array: BigUint64Array<TArrayBuffer>) => unknown, thisArg?: any): number;
  forEach(callbackfn: (value: bigint, index: number, array: BigUint64Array<TArrayBuffer>) => void, thisArg?: any): void;
  includes(searchElement: bigint, fromIndex?: number): boolean;
  indexOf(searchElement: bigint, fromIndex?: number): number;
  join(separator?: string): string;
  keys(): ArrayIterator<number>;
  lastIndexOf(searchElement: bigint, fromIndex?: number): number;
  map(callbackfn: (value: bigint, index: number, array: BigUint64Array<TArrayBuffer>) => bigint, thisArg?: any): BigUint64Array<ArrayBuffer>;
  reduce(callbackfn: (previousValue: bigint, currentValue: bigint, currentIndex: number, array: BigUint64Array<TArrayBuffer>) => bigint): bigint;
  reduce<U>(callbackfn: (previousValue: U, currentValue: bigint, currentIndex: number, array: BigUint64Array<TArrayBuffer>) => U, initialValue: U): U;
  reduceRight(callbackfn: (previousValue: bigint, currentValue: bigint, currentIndex: number, array: BigUint64Array<TArrayBuffer>) => bigint): bigint;
  reduceRight<U>(callbackfn: (previousValue: U, currentValue: bigint, currentIndex: number, array: BigUint64Array<TArrayBuffer>) => U, initialValue: U): U;
  reverse(): BigUint64Array<TArrayBuffer>;
  set(array: ArrayLike<bigint>, offset?: number): void;
  slice(start?: number, end?: number): BigUint64Array<ArrayBuffer>;
  some(predicate: (value: bigint, index: number, array: BigUint64Array<TArrayBuffer>) => boolean, thisArg?: any): boolean;
  sort(compareFn?: (a: bigint, b: bigint) => number | bigint): BigUint64Array<TArrayBuffer>;
  subarray(begin?: number, end?: number): BigUint64Array<TArrayBuffer>;
  toLocaleString(): string;
  toLocaleString(locales: string | string[], options?: Intl$NumberFormatOptions): string;
  toReversed(): BigUint64Array<ArrayBuffer>;
  toSorted(compareFn?: (a: bigint, b: bigint) => number): BigUint64Array<ArrayBuffer>;
  toString(): string;
  values(): ArrayIterator<bigint>;
  with(index: number, value: bigint): BigUint64Array<ArrayBuffer>;
  [Symbol.iterator](): ArrayIterator<bigint>;
  [index: number]: bigint;
}
interface BigUint64ArrayConstructor {
  readonly prototype: BigUint64Array<ArrayBufferLike>;
  new (length?: number): BigUint64Array<ArrayBuffer>;
  new (array: ArrayLike<bigint> | Iterable<bigint>): BigUint64Array<ArrayBuffer>;
  new <TArrayBuffer extends ArrayBufferLike = ArrayBuffer>(buffer: TArrayBuffer, byteOffset?: number, length?: number): BigUint64Array<TArrayBuffer>;
  new (buffer: ArrayBuffer, byteOffset?: number, length?: number): BigUint64Array<ArrayBuffer>;
  new (array: ArrayLike<bigint> | ArrayBuffer): BigUint64Array<ArrayBuffer>;
  readonly BYTES_PER_ELEMENT: number;
  of(...items: bigint[]): BigUint64Array<ArrayBuffer>;
  from(arrayLike: ArrayLike<bigint>): BigUint64Array<ArrayBuffer>;
  from<U>(arrayLike: ArrayLike<U>, mapfn: (v: U, k: number) => bigint, thisArg?: any): BigUint64Array<ArrayBuffer>;
  from(elements: Iterable<bigint>): BigUint64Array<ArrayBuffer>;
  from<T>(elements: Iterable<T>, mapfn?: (v: T, k: number) => bigint, thisArg?: any): BigUint64Array<ArrayBuffer>;
}
declare var BigUint64Array: BigUint64ArrayConstructor;

interface PromiseConstructor {
  readonly [Symbol.species]: any;
  readonly prototype: Promise<any>;
  new <T>(
    executor: (resolve: (value: T | PromiseLike<T>) => void, reject: (reason?: any) => void) => void,
  ): Promise<T>;
  all<T extends readonly unknown[] | []>(values: T): Promise<{ -readonly [P in keyof T]: Awaited<T[P]> }>;
  all<T>(values: Iterable<T | PromiseLike<T>>): Promise<Awaited<T>[]>;
  race<T extends readonly unknown[] | []>(values: T): Promise<Awaited<T[number]>>;
  race<T>(values: Iterable<T | PromiseLike<T>>): Promise<Awaited<T>>;
  any<T extends readonly unknown[] | []>(values: T): Promise<Awaited<T[number]>>;
  any<T>(values: Iterable<T | PromiseLike<T>>): Promise<Awaited<T>>;
  allSettled<T extends readonly unknown[] | []>(
    values: T,
  ): Promise<{ -readonly [P in keyof T]: PromiseSettledResult<Awaited<T[P]>> }>;
  allSettled<T>(values: Iterable<T | PromiseLike<T>>): Promise<PromiseSettledResult<Awaited<T>>[]>;
  resolve(): Promise<void>;
  resolve<T>(value: T): Promise<Awaited<T>>;
  resolve<T>(value: T | PromiseLike<T>): Promise<Awaited<T>>;
  reject<T = never>(reason?: any): Promise<T>;
  try<T, U extends unknown[]>(callbackFn: (...args: U) => T | PromiseLike<T>, ...args: U): Promise<Awaited<T>>;
  withResolvers<T>(): {
    promise: Promise<T>;
    resolve: (value: T | PromiseLike<T>) => void;
    reject: (reason?: any) => void;
  };
}
declare var Promise: PromiseConstructor;

interface String {
  readonly [index: number]: string;
  [Symbol.iterator](): StringIterator<string>;
  toString(): string;
  charAt(pos: number): string;
  charCodeAt(index: number): number;
  codePointAt(pos: number): number | undefined;
  concat(...strings: string[]): string;
  indexOf(searchString: string, position?: number): number;
  lastIndexOf(searchString: string, position?: number): number;
  localeCompare(that: string, locales?: string | string[], options?: Intl$CollatorOptions): number;
  localeCompare(that: string, locales?: Intl$LocalesArgument, options?: Intl$CollatorOptions): number;
  match(regexp: string | RegExp): RegExpMatchArray | null;
  matchAll(regexp: RegExp): RegExpStringIterator<RegExpExecArray>;
  normalize(form?: string): string;
  replace(searchValue: string | RegExp, replaceValue: string): string;
  replace(searchValue: string, replacer: (substring: string, offset: number, string: string) => string): string;
  replace(searchValue: RegExp, replacer: (substring: string, ...args: any[]) => string): string;
  replaceAll(searchValue: string | RegExp, replaceValue: string): string;
  replaceAll(searchValue: string, replacer: (substring: string, offset: number, string: string) => string): string;
  replaceAll(searchValue: RegExp, replacer: (substring: string, ...args: any[]) => string): string;
  search(regexp: string | RegExp): number;
  slice(start?: number, end?: number): string;
  split(separator: string | RegExp, limit?: number): string[];
  substring(start: number, end?: number): string;
  substr(from: number, length?: number): string;
  anchor(name: string): string;
  big(): string;
  blink(): string;
  bold(): string;
  fixed(): string;
  fontcolor(color: string): string;
  fontsize(size: number): string;
  fontsize(size: string): string;
  italics(): string;
  link(url: string): string;
  small(): string;
  strike(): string;
  sub(): string;
  sup(): string;
  trimLeft(): string;
  trimRight(): string;
  toLowerCase(): string;
  toLocaleLowerCase(locales?: any): string;
  toUpperCase(): string;
  toLocaleUpperCase(locales?: any): string;
  trim(): string;
  trimStart(): string;
  trimEnd(): string;
  at(index: number): string | undefined;
  includes(searchString: string, position?: number): boolean;
  startsWith(searchString: string, position?: number): boolean;
  endsWith(searchString: string, endPosition?: number): boolean;
  padStart(maxLength: number, fillString?: string): string;
  padEnd(maxLength: number, fillString?: string): string;
  repeat(count: number): string;
  isWellFormed(): boolean;
  toWellFormed(): string;
  readonly length: number;
  valueOf(): string;
}
interface StringConstructor {
  new (value?: any): String;
  (value?: any): string;
  readonly prototype: String;
  fromCharCode(...codes: number[]): string;
  fromCodePoint(...codePoints: number[]): string;
  raw(template: { raw: readonly string[] | ArrayLike<string>; }, ...substitutions: any[]): string;
}
declare var String: StringConstructor;

interface SharedArrayBuffer {
  readonly byteLength: number;
  readonly growable: boolean;
  readonly maxByteLength: number;
  grow(newByteLength?: number): void;
  slice(begin?: number, end?: number): SharedArrayBuffer;
  readonly [Symbol.toStringTag]: "SharedArrayBuffer";
}
interface SharedArrayBufferConstructor {
  readonly prototype: SharedArrayBuffer;
  new (byteLength?: number, options?: { maxByteLength?: number }): SharedArrayBuffer;
  readonly [Symbol.species]: any;
}
declare var SharedArrayBuffer: SharedArrayBufferConstructor;
interface Atomics {
  add(typedArray: any, index: number, value: any): any;
  and(typedArray: any, index: number, value: any): any;
  compareExchange(typedArray: any, index: number, expectedValue: any, replacementValue: any): any;
  exchange(typedArray: any, index: number, value: any): any;
  isLockFree(size: number): boolean;
  load(typedArray: any, index: number): any;
  notify(typedArray: any, index: number, count?: number): number;
  or(typedArray: any, index: number, value: any): any;
  store(typedArray: any, index: number, value: any): any;
  sub(typedArray: any, index: number, value: any): any;
  wait(typedArray: any, index: number, value: any, timeout?: number): "ok" | "not-equal" | "timed-out";
  waitAsync(typedArray: any, index: number, value: any, timeout?: number): any;
  xor(typedArray: any, index: number, value: any): any;
  readonly [Symbol.toStringTag]: "Atomics";
}
declare var Atomics: Atomics;
interface TemplateStringsArray extends ReadonlyArray<string> {
  readonly raw: readonly string[];
}
interface ArrayLike<T> {
  readonly length: number;
  readonly [n: number]: T;
}
interface ArrayConstructor {
  new (arrayLength?: number): any[];
  new <T>(arrayLength: number): T[];
  new <T>(...items: T[]): T[];
  (arrayLength?: number): any[];
  <T>(arrayLength: number): T[];
  <T>(...items: T[]): T[];
  isArray(arg: unknown): arg is unknown[];
  readonly prototype: any[];
  from<T>(arrayLike: ArrayLike<T>): T[];
  from<T, U>(arrayLike: ArrayLike<T>, mapfn: (v: T, k: number) => U, thisArg?: any): U[];
  from<T>(iterable: Iterable<T> | ArrayLike<T>): T[];
  from<T, U>(iterable: Iterable<T> | ArrayLike<T>, mapfn: (v: T, k: number) => U, thisArg?: any): U[];
  of<T>(...items: T[]): T[];
  fromAsync<T>(
    iterableOrArrayLike: AsyncIterable<T> | Iterable<T | PromiseLike<T>> | ArrayLike<T | PromiseLike<T>>,
  ): Promise<T[]>;
  fromAsync<T, U>(
    iterableOrArrayLike: AsyncIterable<T> | Iterable<T> | ArrayLike<T>,
    mapFn: (value: Awaited<T>, index: number) => U,
    thisArg?: any,
  ): Promise<Awaited<U>[]>;
  readonly [Symbol.species]: any;
}
declare var Array: ArrayConstructor;

type Intl$UnicodeBCP47LocaleIdentifier = string;
type Intl$LocalesArgument =
  | Intl$UnicodeBCP47LocaleIdentifier
  | Intl$Locale
  | readonly (Intl$UnicodeBCP47LocaleIdentifier | Intl$Locale)[]
  | undefined;
interface Intl$CollatorOptions {
  usage?: "sort" | "search" | undefined;
  localeMatcher?: "lookup" | "best fit" | undefined;
  numeric?: boolean | undefined;
  caseFirst?: "upper" | "lower" | "false" | undefined;
  sensitivity?: "base" | "accent" | "case" | "variant" | undefined;
  collation?:
    | "big5han"
    | "compat"
    | "default"
    | "dict"
    | "direct"
    | "ducet"
    | "emoji"
    | "eor"
    | "gb2312"
    | "phonebk"
    | "phonetic"
    | "pinyin"
    | "reformed"
    | "searchjl"
    | "stroke"
    | "trad"
    | "unihan"
    | "zhuyin"
    | undefined;
  ignorePunctuation?: boolean | undefined;
}
interface Intl$ResolvedCollatorOptions {
  locale: string;
  usage: string;
  sensitivity: string;
  ignorePunctuation: boolean;
  collation: string;
  caseFirst: string;
  numeric: boolean;
}
interface Intl$Collator {
  compare(x: string, y: string): number;
  resolvedOptions(): Intl$ResolvedCollatorOptions;
}
interface Intl$CollatorConstructor {
  new (locales?: string | string[], options?: Intl$CollatorOptions): Intl$Collator;
  (locales?: string | string[], options?: Intl$CollatorOptions): Intl$Collator;
  new (locales?: Intl$LocalesArgument, options?: Intl$CollatorOptions): Intl$Collator;
  (locales?: Intl$LocalesArgument, options?: Intl$CollatorOptions): Intl$Collator;
  supportedLocalesOf(locales: Intl$LocalesArgument, options?: Intl$CollatorOptions): string[];
}
type Intl$NumberFormatOptionsStyle = "decimal" | "percent" | "currency" | "unit";
type Intl$NumberFormatOptionsCurrencyDisplay = "code" | "symbol" | "name" | "narrowSymbol";
type Intl$NumberFormatOptionsUseGrouping = "min2" | "auto" | "always" | "true" | "false" | boolean;
type Intl$ResolvedNumberFormatOptionsUseGrouping = "min2" | "auto" | "always" | false;
type Intl$NumberFormatOptionsSignDisplay = "auto" | "never" | "always" | "exceptZero" | "negative";
interface Intl$NumberFormatOptions {
  localeMatcher?: "lookup" | "best fit" | undefined;
  style?: Intl$NumberFormatOptionsStyle | undefined;
  currency?: string | undefined;
  currencyDisplay?: Intl$NumberFormatOptionsCurrencyDisplay | undefined;
  useGrouping?: Intl$NumberFormatOptionsUseGrouping | undefined;
  minimumIntegerDigits?: number | undefined;
  minimumFractionDigits?: number | undefined;
  maximumFractionDigits?: number | undefined;
  minimumSignificantDigits?: number | undefined;
  maximumSignificantDigits?: number | undefined;
  numberingSystem?: string | undefined;
  compactDisplay?: "short" | "long" | undefined;
  notation?: "standard" | "scientific" | "engineering" | "compact" | undefined;
  signDisplay?: Intl$NumberFormatOptionsSignDisplay | undefined;
  unit?: string | undefined;
  unitDisplay?: "short" | "long" | "narrow" | undefined;
  currencySign?: "standard" | "accounting" | undefined;
  roundingPriority?: "auto" | "morePrecision" | "lessPrecision" | undefined;
  roundingIncrement?:
    | 1
    | 2
    | 5
    | 10
    | 20
    | 25
    | 50
    | 100
    | 200
    | 250
    | 500
    | 1000
    | 2000
    | 2500
    | 5000
    | undefined;
  roundingMode?:
    | "ceil"
    | "floor"
    | "expand"
    | "trunc"
    | "halfCeil"
    | "halfFloor"
    | "halfExpand"
    | "halfTrunc"
    | "halfEven"
    | undefined;
  trailingZeroDisplay?: "auto" | "stripIfInteger" | undefined;
}
interface Intl$ResolvedNumberFormatOptions {
  locale: string;
  numberingSystem: string;
  style: Intl$NumberFormatOptionsStyle;
  currency?: string;
  currencyDisplay?: Intl$NumberFormatOptionsCurrencyDisplay;
  minimumIntegerDigits: number;
  minimumFractionDigits?: number;
  maximumFractionDigits?: number;
  minimumSignificantDigits?: number;
  maximumSignificantDigits?: number;
  useGrouping: Intl$ResolvedNumberFormatOptionsUseGrouping;
  compactDisplay?: "short" | "long";
  notation: "standard" | "scientific" | "engineering" | "compact";
  signDisplay: Intl$NumberFormatOptionsSignDisplay;
  unit?: string;
  unitDisplay?: "short" | "long" | "narrow";
  currencySign?: "standard" | "accounting";
  roundingPriority: "auto" | "morePrecision" | "lessPrecision";
  roundingMode:
    | "ceil"
    | "floor"
    | "expand"
    | "trunc"
    | "halfCeil"
    | "halfFloor"
    | "halfExpand"
    | "halfTrunc"
    | "halfEven";
  roundingIncrement: 1 | 2 | 5 | 10 | 20 | 25 | 50 | 100 | 200 | 250 | 500 | 1000 | 2000 | 2500 | 5000;
  trailingZeroDisplay: "auto" | "stripIfInteger";
}
type Intl$NumberFormatPartTypes =
  | "literal"
  | "nan"
  | "infinity"
  | "percent"
  | "integer"
  | "group"
  | "decimal"
  | "fraction"
  | "plusSign"
  | "minusSign"
  | "percentSign"
  | "currency"
  | "compact"
  | "exponentInteger"
  | "exponentMinusSign"
  | "exponentSeparator"
  | "unit"
  | "unknown";
type Intl$NumberFormatRangePartTypes = Intl$NumberFormatPartTypes | "approximatelySign";
interface Intl$NumberFormatPart {
  type: Intl$NumberFormatPartTypes;
  value: string;
}
interface Intl$NumberRangeFormatPart {
  type: Intl$NumberFormatRangePartTypes;
  value: string;
  source: "startRange" | "endRange" | "shared";
}
type Intl$StringNumericLiteral = `${number}` | "Infinity" | "-Infinity" | "+Infinity";
interface Intl$NumberFormat {
  format(value: number | bigint | Intl$StringNumericLiteral): string;
  resolvedOptions(): Intl$ResolvedNumberFormatOptions;
  formatToParts(number?: number | bigint): Intl$NumberFormatPart[];
  formatToParts(value: number | bigint | Intl$StringNumericLiteral): Intl$NumberFormatPart[];
  formatRange(start: number | bigint | Intl$StringNumericLiteral, end: number | bigint | Intl$StringNumericLiteral): string;
  formatRangeToParts(
    start: number | bigint | Intl$StringNumericLiteral,
    end: number | bigint | Intl$StringNumericLiteral,
  ): Intl$NumberRangeFormatPart[];
}
interface Intl$NumberFormatConstructor {
  new (locales?: string | string[], options?: Intl$NumberFormatOptions): Intl$NumberFormat;
  (locales?: string | string[], options?: Intl$NumberFormatOptions): Intl$NumberFormat;
  new (locales?: Intl$LocalesArgument, options?: Intl$NumberFormatOptions): Intl$NumberFormat;
  (locales?: Intl$LocalesArgument, options?: Intl$NumberFormatOptions): Intl$NumberFormat;
  supportedLocalesOf(locales: Intl$LocalesArgument, options?: Intl$NumberFormatOptions): string[];
  readonly prototype: Intl$NumberFormat;
}
interface Intl$DateTimeFormatOptions {
  localeMatcher?: "best fit" | "lookup" | undefined;
  weekday?: "long" | "short" | "narrow" | undefined;
  era?: "long" | "short" | "narrow" | undefined;
  year?: "numeric" | "2-digit" | undefined;
  month?: "numeric" | "2-digit" | "long" | "short" | "narrow" | undefined;
  day?: "numeric" | "2-digit" | undefined;
  hour?: "numeric" | "2-digit" | undefined;
  minute?: "numeric" | "2-digit" | undefined;
  second?: "numeric" | "2-digit" | undefined;
  timeZoneName?: "short" | "long" | "shortOffset" | "longOffset" | "shortGeneric" | "longGeneric" | undefined;
  formatMatcher?: "best fit" | "basic" | undefined;
  hour12?: boolean | undefined;
  timeZone?: string | undefined;
  calendar?: string | undefined;
  dayPeriod?: "narrow" | "short" | "long" | undefined;
  numberingSystem?: string | undefined;
  dateStyle?: "full" | "long" | "medium" | "short" | undefined;
  timeStyle?: "full" | "long" | "medium" | "short" | undefined;
  hourCycle?: "h11" | "h12" | "h23" | "h24" | undefined;
  fractionalSecondDigits?: 1 | 2 | 3 | undefined;
}
interface Intl$ResolvedDateTimeFormatOptions {
  locale: string;
  calendar: string;
  numberingSystem: string;
  timeZone: string;
  hour12?: boolean;
  weekday?: string;
  era?: string;
  year?: string;
  month?: string;
  day?: string;
  hour?: string;
  minute?: string;
  second?: string;
  timeZoneName?: string;
  formatMatcher?: "basic" | "best fit";
  dateStyle?: "full" | "long" | "medium" | "short";
  timeStyle?: "full" | "long" | "medium" | "short";
  hourCycle?: "h11" | "h12" | "h23" | "h24";
  dayPeriod?: "narrow" | "short" | "long";
  fractionalSecondDigits?: 1 | 2 | 3;
}
type Intl$DateTimeFormatPartTypes =
  | "day"
  | "dayPeriod"
  | "era"
  | "hour"
  | "literal"
  | "minute"
  | "month"
  | "second"
  | "timeZoneName"
  | "weekday"
  | "year"
  | "unknown"
  | "fractionalSecond";
interface Intl$DateTimeFormatPart {
  type: Intl$DateTimeFormatPartTypes;
  value: string;
}
interface Intl$DateTimeRangeFormatPart extends Intl$DateTimeFormatPart {
  source: "startRange" | "endRange" | "shared";
}
interface Intl$DateTimeFormat {
  format(date?: Date | number): string;
  resolvedOptions(): Intl$ResolvedDateTimeFormatOptions;
  formatToParts(date?: Date | number): Intl$DateTimeFormatPart[];
  formatRange(startDate: Date | number | bigint, endDate: Date | number | bigint): string;
  formatRangeToParts(startDate: Date | number | bigint, endDate: Date | number | bigint): Intl$DateTimeRangeFormatPart[];
}
interface Intl$DateTimeFormatConstructor {
  new (locales?: string | string[], options?: Intl$DateTimeFormatOptions): Intl$DateTimeFormat;
  (locales?: string | string[], options?: Intl$DateTimeFormatOptions): Intl$DateTimeFormat;
  new (locales?: Intl$LocalesArgument, options?: Intl$DateTimeFormatOptions): Intl$DateTimeFormat;
  (locales?: Intl$LocalesArgument, options?: Intl$DateTimeFormatOptions): Intl$DateTimeFormat;
  supportedLocalesOf(locales: Intl$LocalesArgument, options?: Intl$DateTimeFormatOptions): string[];
  readonly prototype: Intl$DateTimeFormat;
}
type Intl$LDMLPluralRule = "zero" | "one" | "two" | "few" | "many" | "other";
type Intl$PluralRuleType = "cardinal" | "ordinal";
interface Intl$PluralRulesOptions {
  localeMatcher?: "lookup" | "best fit" | undefined;
  type?: Intl$PluralRuleType | undefined;
  minimumIntegerDigits?: number | undefined;
  minimumFractionDigits?: number | undefined;
  maximumFractionDigits?: number | undefined;
  minimumSignificantDigits?: number | undefined;
  maximumSignificantDigits?: number | undefined;
}
interface Intl$ResolvedPluralRulesOptions {
  locale: string;
  pluralCategories: Intl$LDMLPluralRule[];
  type: Intl$PluralRuleType;
  minimumIntegerDigits: number;
  minimumFractionDigits: number;
  maximumFractionDigits: number;
  minimumSignificantDigits?: number;
  maximumSignificantDigits?: number;
}
interface Intl$PluralRules {
  resolvedOptions(): Intl$ResolvedPluralRulesOptions;
  select(n: number): Intl$LDMLPluralRule;
  selectRange(start: number, end: number): Intl$LDMLPluralRule;
}
interface Intl$PluralRulesConstructor {
  new (locales?: string | readonly string[], options?: Intl$PluralRulesOptions): Intl$PluralRules;
  (locales?: string | readonly string[], options?: Intl$PluralRulesOptions): Intl$PluralRules;
  new (locales?: Intl$LocalesArgument, options?: Intl$PluralRulesOptions): Intl$PluralRules;
  (locales?: Intl$LocalesArgument, options?: Intl$PluralRulesOptions): Intl$PluralRules;
  supportedLocalesOf(locales: Intl$LocalesArgument, options?: { localeMatcher?: "lookup" | "best fit" }): string[];
}
type Intl$RelativeTimeFormatUnitSingular =
  | "year"
  | "quarter"
  | "month"
  | "week"
  | "day"
  | "hour"
  | "minute"
  | "second";
type Intl$RelativeTimeFormatUnit = Intl$RelativeTimeFormatUnitSingular | `${Intl$RelativeTimeFormatUnitSingular}s`;
type Intl$RelativeTimeFormatLocaleMatcher = "lookup" | "best fit";
type Intl$RelativeTimeFormatNumeric = "always" | "auto";
type Intl$RelativeTimeFormatStyle = "long" | "short" | "narrow";
interface Intl$RelativeTimeFormatOptions {
  localeMatcher?: Intl$RelativeTimeFormatLocaleMatcher;
  numeric?: Intl$RelativeTimeFormatNumeric;
  style?: Intl$RelativeTimeFormatStyle;
}
interface Intl$ResolvedRelativeTimeFormatOptions {
  locale: Intl$UnicodeBCP47LocaleIdentifier;
  style: Intl$RelativeTimeFormatStyle;
  numeric: Intl$RelativeTimeFormatNumeric;
  numberingSystem: string;
}
type Intl$RelativeTimeFormatPart =
  | { type: "literal"; value: string }
  | {
      type: Exclude<Intl$NumberFormatPartTypes, "literal">;
      value: string;
      unit: Intl$RelativeTimeFormatUnitSingular;
    };
interface Intl$RelativeTimeFormat {
  format(value: number, unit: Intl$RelativeTimeFormatUnit): string;
  formatToParts(value: number, unit: Intl$RelativeTimeFormatUnit): Intl$RelativeTimeFormatPart[];
  resolvedOptions(): Intl$ResolvedRelativeTimeFormatOptions;
}
type Intl$LocaleHourCycleKey = "h12" | "h23" | "h11" | "h24";
type Intl$LocaleCollationCaseFirst = "upper" | "lower" | "false";
interface Intl$LocaleOptions {
  baseName?: string;
  calendar?: string;
  caseFirst?: Intl$LocaleCollationCaseFirst;
  collation?: string;
  hourCycle?: Intl$LocaleHourCycleKey;
  language?: string;
  numberingSystem?: string;
  numeric?: boolean;
  region?: string;
  script?: string;
}
interface Intl$Locale extends Intl$LocaleOptions {
  baseName: string;
  language: string;
  maximize(): Intl$Locale;
  minimize(): Intl$Locale;
  toString(): Intl$UnicodeBCP47LocaleIdentifier;
}
type Intl$DisplayNamesFallback = "code" | "none";
type Intl$DisplayNamesType = "language" | "region" | "script" | "calendar" | "dateTimeField" | "currency";
type Intl$DisplayNamesLanguageDisplay = "dialect" | "standard";
interface Intl$DisplayNamesOptions {
  localeMatcher?: Intl$RelativeTimeFormatLocaleMatcher;
  style?: Intl$RelativeTimeFormatStyle;
  type: Intl$DisplayNamesType;
  languageDisplay?: Intl$DisplayNamesLanguageDisplay;
  fallback?: Intl$DisplayNamesFallback;
}
interface Intl$ResolvedDisplayNamesOptions {
  locale: Intl$UnicodeBCP47LocaleIdentifier;
  style: Intl$RelativeTimeFormatStyle;
  type: Intl$DisplayNamesType;
  fallback: Intl$DisplayNamesFallback;
  languageDisplay?: Intl$DisplayNamesLanguageDisplay;
}
interface Intl$DisplayNames {
  of(code: string): string | undefined;
  resolvedOptions(): Intl$ResolvedDisplayNamesOptions;
}
type Intl$ListFormatLocaleMatcher = "lookup" | "best fit";
type Intl$ListFormatType = "conjunction" | "disjunction" | "unit";
type Intl$ListFormatStyle = "long" | "short" | "narrow";
interface Intl$ListFormatOptions {
  localeMatcher?: Intl$ListFormatLocaleMatcher | undefined;
  type?: Intl$ListFormatType | undefined;
  style?: Intl$ListFormatStyle | undefined;
}
interface Intl$ResolvedListFormatOptions {
  locale: string;
  style: Intl$ListFormatStyle;
  type: Intl$ListFormatType;
}
interface Intl$ListFormat {
  format(list: Iterable<string>): string;
  formatToParts(list: Iterable<string>): { type: "element" | "literal"; value: string }[];
  resolvedOptions(): Intl$ResolvedListFormatOptions;
}
interface Intl$SegmenterOptions {
  localeMatcher?: "best fit" | "lookup" | undefined;
  granularity?: "grapheme" | "word" | "sentence" | undefined;
}
interface Intl$ResolvedSegmenterOptions {
  locale: string;
  granularity: "grapheme" | "word" | "sentence";
}
interface Intl$SegmentData {
  segment: string;
  index: number;
  input: string;
  isWordLike?: boolean;
}
interface Intl$SegmentIterator<T> extends IteratorObject<T, undefined, unknown> {
  [Symbol.iterator](): Intl$SegmentIterator<T>;
}
interface Intl$Segments {
  containing(codeUnitIndex?: number): Intl$SegmentData | undefined;
  [Symbol.iterator](): Intl$SegmentIterator<Intl$SegmentData>;
}
interface Intl$Segmenter {
  segment(input: string): Intl$Segments;
  resolvedOptions(): Intl$ResolvedSegmenterOptions;
}
type Intl$DurationFormatUnit =
  | "years"
  | "months"
  | "weeks"
  | "days"
  | "hours"
  | "minutes"
  | "seconds"
  | "milliseconds"
  | "microseconds"
  | "nanoseconds";
interface Intl$DurationFormat {
  format(duration: Partial<Record<Intl$DurationFormatUnit, number>>): string;
  formatToParts(duration: Partial<Record<Intl$DurationFormatUnit, number>>): any[];
  resolvedOptions(): any;
}
declare var Intl: {
  readonly Collator: Intl$CollatorConstructor;
  readonly NumberFormat: Intl$NumberFormatConstructor;
  readonly DateTimeFormat: Intl$DateTimeFormatConstructor;
  readonly PluralRules: Intl$PluralRulesConstructor;
  readonly RelativeTimeFormat: {
    new (locales?: Intl$LocalesArgument, options?: Intl$RelativeTimeFormatOptions): Intl$RelativeTimeFormat;
    supportedLocalesOf(locales?: Intl$LocalesArgument, options?: Intl$RelativeTimeFormatOptions): string[];
  };
  readonly Locale: {
    new (tag: Intl$UnicodeBCP47LocaleIdentifier | Intl$Locale, options?: Intl$LocaleOptions): Intl$Locale;
  };
  readonly DisplayNames: {
    prototype: Intl$DisplayNames;
    new (locales: Intl$LocalesArgument, options: Intl$DisplayNamesOptions): Intl$DisplayNames;
    supportedLocalesOf(
      locales?: Intl$LocalesArgument,
      options?: { localeMatcher?: Intl$RelativeTimeFormatLocaleMatcher },
    ): string[];
  };
  readonly ListFormat: {
    prototype: Intl$ListFormat;
    new (locales?: Intl$LocalesArgument, options?: Intl$ListFormatOptions): Intl$ListFormat;
    supportedLocalesOf(
      locales: Intl$LocalesArgument,
      options?: Pick<Intl$ListFormatOptions, "localeMatcher">,
    ): string[];
  };
  readonly Segmenter: {
    prototype: Intl$Segmenter;
    new (locales?: Intl$LocalesArgument, options?: Intl$SegmenterOptions): Intl$Segmenter;
    supportedLocalesOf(
      locales: Intl$LocalesArgument,
      options?: Pick<Intl$SegmenterOptions, "localeMatcher">,
    ): string[];
  };
  readonly DurationFormat: {
    prototype: Intl$DurationFormat;
    new (locales?: Intl$LocalesArgument, options?: any): Intl$DurationFormat;
    supportedLocalesOf(locales?: Intl$LocalesArgument, options?: any): string[];
  };
  getCanonicalLocales(locale?: string | readonly string[]): string[];
  supportedValuesOf(
    key: "calendar" | "collation" | "currency" | "numberingSystem" | "timeZone" | "unit",
  ): string[];
};

interface ConcatArray<T> {
  readonly length: number;
  readonly [n: number]: T;
  join(separator?: string): string;
  slice(start?: number, end?: number): T[];
}
interface ReadonlyArray<T> {
  readonly length: number;
  toString(): string;
  toLocaleString(): string;
  concat(...items: ConcatArray<T>[]): T[];
  concat(...items: (T | ConcatArray<T>)[]): T[];
  join(separator?: string): string;
  slice(start?: number, end?: number): T[];
  indexOf(searchElement: T, fromIndex?: number): number;
  lastIndexOf(searchElement: T, fromIndex?: number): number;
  every<S extends T>(predicate: (value: T, index: number, array: readonly T[]) => value is S, thisArg?: any): this is readonly S[];
  every(predicate: (value: T, index: number, array: readonly T[]) => unknown, thisArg?: any): boolean;
  some(predicate: (value: T, index: number, array: readonly T[]) => unknown, thisArg?: any): boolean;
  forEach(callbackfn: (value: T, index: number, array: readonly T[]) => void, thisArg?: any): void;
  map<U>(callbackfn: (value: T, index: number, array: readonly T[]) => U, thisArg?: any): U[];
  filter<S extends T>(predicate: (value: T, index: number, array: readonly T[]) => value is S, thisArg?: any): S[];
  filter(predicate: (value: T, index: number, array: readonly T[]) => unknown, thisArg?: any): T[];
  reduce(callbackfn: (previousValue: T, currentValue: T, currentIndex: number, array: readonly T[]) => T): T;
  reduce(callbackfn: (previousValue: T, currentValue: T, currentIndex: number, array: readonly T[]) => T, initialValue: T): T;
  reduce<U>(callbackfn: (previousValue: U, currentValue: T, currentIndex: number, array: readonly T[]) => U, initialValue: U): U;
  reduceRight(callbackfn: (previousValue: T, currentValue: T, currentIndex: number, array: readonly T[]) => T): T;
  reduceRight(callbackfn: (previousValue: T, currentValue: T, currentIndex: number, array: readonly T[]) => T, initialValue: T): T;
  reduceRight<U>(callbackfn: (previousValue: U, currentValue: T, currentIndex: number, array: readonly T[]) => U, initialValue: U): U;
  readonly [n: number]: T;
  find<S extends T>(predicate: (value: T, index: number, obj: readonly T[]) => value is S, thisArg?: any): S | undefined;
  find(predicate: (value: T, index: number, obj: readonly T[]) => unknown, thisArg?: any): T | undefined;
  findIndex(predicate: (value: T, index: number, obj: readonly T[]) => unknown, thisArg?: any): number;
  toLocaleString(
    locales: string | string[],
    options?: Intl$NumberFormatOptions & Intl$DateTimeFormatOptions,
  ): string;
  [Symbol.iterator](): ArrayIterator<T>;
  entries(): ArrayIterator<[number, T]>;
  keys(): ArrayIterator<number>;
  values(): ArrayIterator<T>;
  includes(searchElement: T, fromIndex?: number): boolean;
  flatMap<U, This = undefined>(callback: (this: This, value: T, index: number, array: T[]) => U | ReadonlyArray<U>, thisArg?: This): U[];
  flat<A, D extends number = 1>(this: A, depth?: D): FlatArray<A, D>[];
  at(index: number): T | undefined;
  findLast<S extends T>(predicate: (value: T, index: number, array: readonly T[]) => value is S, thisArg?: any): S | undefined;
  findLast(predicate: (value: T, index: number, array: readonly T[]) => unknown, thisArg?: any): T | undefined;
  findLastIndex(predicate: (value: T, index: number, array: readonly T[]) => unknown, thisArg?: any): number;
  toReversed(): T[];
  toSorted(compareFn?: (a: T, b: T) => number): T[];
  toSpliced(start: number, deleteCount: number, ...items: T[]): T[];
  toSpliced(start: number, deleteCount?: number): T[];
  with(index: number, value: T): T[];
}
interface Array<T> {
  length: number;
  toString(): string;
  toLocaleString(): string;
  pop(): T | undefined;
  push(...items: T[]): number;
  concat(...items: ConcatArray<T>[]): T[];
  concat(...items: (T | ConcatArray<T>)[]): T[];
  join(separator?: string): string;
  reverse(): T[];
  shift(): T | undefined;
  slice(start?: number, end?: number): T[];
  sort(compareFn?: (a: T, b: T) => number): this;
  splice(start: number, deleteCount?: number): T[];
  splice(start: number, deleteCount: number, ...items: T[]): T[];
  unshift(...items: T[]): number;
  indexOf(searchElement: T, fromIndex?: number): number;
  lastIndexOf(searchElement: T, fromIndex?: number): number;
  every<S extends T>(predicate: (value: T, index: number, array: T[]) => value is S, thisArg?: any): this is S[];
  every(predicate: (value: T, index: number, array: T[]) => unknown, thisArg?: any): boolean;
  some(predicate: (value: T, index: number, array: T[]) => unknown, thisArg?: any): boolean;
  forEach(callbackfn: (value: T, index: number, array: T[]) => void, thisArg?: any): void;
  map<U>(callbackfn: (value: T, index: number, array: T[]) => U, thisArg?: any): U[];
  filter<S extends T>(predicate: (value: T, index: number, array: T[]) => value is S, thisArg?: any): S[];
  filter(predicate: (value: T, index: number, array: T[]) => unknown, thisArg?: any): T[];
  reduce(callbackfn: (previousValue: T, currentValue: T, currentIndex: number, array: T[]) => T): T;
  reduce(callbackfn: (previousValue: T, currentValue: T, currentIndex: number, array: T[]) => T, initialValue: T): T;
  reduce<U>(callbackfn: (previousValue: U, currentValue: T, currentIndex: number, array: T[]) => U, initialValue: U): U;
  reduceRight(callbackfn: (previousValue: T, currentValue: T, currentIndex: number, array: T[]) => T): T;
  reduceRight(callbackfn: (previousValue: T, currentValue: T, currentIndex: number, array: T[]) => T, initialValue: T): T;
  reduceRight<U>(callbackfn: (previousValue: U, currentValue: T, currentIndex: number, array: T[]) => U, initialValue: U): U;
  [n: number]: T;
  find<S extends T>(predicate: (value: T, index: number, obj: T[]) => value is S, thisArg?: any): S | undefined;
  find(predicate: (value: T, index: number, obj: T[]) => unknown, thisArg?: any): T | undefined;
  findIndex(predicate: (value: T, index: number, obj: T[]) => unknown, thisArg?: any): number;
  fill(value: T, start?: number, end?: number): this;
  copyWithin(target: number, start: number, end?: number): this;
  toLocaleString(
    locales: string | string[],
    options?: Intl$NumberFormatOptions & Intl$DateTimeFormatOptions,
  ): string;
  [Symbol.iterator](): ArrayIterator<T>;
  entries(): ArrayIterator<[number, T]>;
  keys(): ArrayIterator<number>;
  values(): ArrayIterator<T>;
  includes(searchElement: T, fromIndex?: number): boolean;
  flatMap<U, This = undefined>(callback: (this: This, value: T, index: number, array: T[]) => U | ReadonlyArray<U>, thisArg?: This): U[];
  flat<A, D extends number = 1>(this: A, depth?: D): FlatArray<A, D>[];
  at(index: number): T | undefined;
  findLast<S extends T>(predicate: (value: T, index: number, array: T[]) => value is S, thisArg?: any): S | undefined;
  findLast(predicate: (value: T, index: number, array: T[]) => unknown, thisArg?: any): T | undefined;
  findLastIndex(predicate: (value: T, index: number, array: T[]) => unknown, thisArg?: any): number;
  toReversed(): T[];
  toSorted(compareFn?: (a: T, b: T) => number): T[];
  toSpliced(start: number, deleteCount: number, ...items: T[]): T[];
  toSpliced(start: number, deleteCount?: number): T[];
  with(index: number, value: T): T[];
}
