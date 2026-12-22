// The declarations of the standard library the checker reads (007 FR-012), taken from the declaration files of
// TypeScript 7.0.2 (`lib.es5.d.ts` to `lib.es2024.d.ts`; license in `typescript-lib.LICENSE`) and cut to what rt
// models. A type that holds the member "\u0001open" has more members than the ones written here: reading one of them
// gives a value of no known type instead of an error.

interface Map<K, V> {
  clear(): void;
  delete(key: K): boolean;
  forEach(callbackfn: (value: V, key: K, map: Map<K, V>) => void, thisArg?: any): void;
  get(key: K): V | undefined;
  has(key: K): boolean;
  set(key: K, value: V): Map<K, V>;
  readonly size: number;
  entries(): IterableIterator<[K, V]>;
  keys(): IterableIterator<K>;
  values(): IterableIterator<V>;
  [Symbol.iterator](): IterableIterator<[K, V]>;
  readonly [Symbol.toStringTag]: string;
}
interface MapConstructor {
  new (): Map<any, any>;
  new <K, V>(entries?: Iterable<readonly [K, V]> | null): Map<K, V>;
  readonly prototype: Map<any, any>;
  groupBy: any;
  readonly [Symbol.species]: any;
}
declare const Map: MapConstructor;

interface ReadonlyMap<K, V> {
  forEach(callbackfn: (value: V, key: K, map: ReadonlyMap<K, V>) => void, thisArg?: any): void;
  get(key: K): V | undefined;
  has(key: K): boolean;
  readonly size: number;
  entries(): IterableIterator<[K, V]>;
  keys(): IterableIterator<K>;
  values(): IterableIterator<V>;
  [Symbol.iterator](): IterableIterator<[K, V]>;
}

interface WeakMap<K, V> {
  delete(key: K): boolean;
  get(key: K): V | undefined;
  has(key: K): boolean;
  set(key: K, value: V): WeakMap<K, V>;
  readonly [Symbol.toStringTag]: string;
}
interface WeakMapConstructor {
  new <K = any, V = any>(entries?: Iterable<readonly [K, V]> | null): WeakMap<K, V>;
  readonly prototype: WeakMap<any, any>;
}
declare const WeakMap: WeakMapConstructor;

interface Set<T> {
  add(value: T): Set<T>;
  clear(): void;
  delete(value: T): boolean;
  forEach(callbackfn: (value: T, value2: T, set: Set<T>) => void, thisArg?: any): void;
  has(value: T): boolean;
  readonly size: number;
  entries(): IterableIterator<[T, T]>;
  keys(): IterableIterator<T>;
  values(): IterableIterator<T>;
  [Symbol.iterator](): IterableIterator<T>;
  readonly [Symbol.toStringTag]: string;
}
interface SetConstructor {
  new <T = any>(values?: Iterable<T> | null): Set<T>;
  readonly prototype: Set<any>;
  readonly [Symbol.species]: any;
}
declare const Set: SetConstructor;

interface ReadonlySet<T> {
  forEach(callbackfn: (value: T, value2: T, set: ReadonlySet<T>) => void, thisArg?: any): void;
  has(value: T): boolean;
  readonly size: number;
  entries(): IterableIterator<[T, T]>;
  keys(): IterableIterator<T>;
  values(): IterableIterator<T>;
  [Symbol.iterator](): IterableIterator<T>;
}

interface BigIntConstructor {
  (value: bigint | boolean | number | string): bigint;
  readonly prototype: any;
  asIntN(bits: number, int: bigint): bigint;
  asUintN(bits: number, int: bigint): bigint;
}
declare const BigInt: BigIntConstructor;

interface ArrayBuffer {
  readonly byteLength: number;
  readonly detached: boolean;
  readonly maxByteLength: number;
  readonly resizable: boolean;
  resize(newByteLength?: number): void;
  slice(begin?: number, end?: number): ArrayBuffer;
  transfer(newByteLength?: number): ArrayBuffer;
  transferToFixedLength(newByteLength?: number): ArrayBuffer;
  readonly [Symbol.toStringTag]: "ArrayBuffer";
}
interface ArrayBufferConstructor {
  readonly prototype: ArrayBuffer;
  new (byteLength: number, options?: { maxByteLength?: number }): ArrayBuffer;
  isView(arg: any): boolean;
  readonly [Symbol.species]: any;
}
declare const ArrayBuffer: ArrayBufferConstructor;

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
declare const SharedArrayBuffer: SharedArrayBufferConstructor;

interface DataView<TArrayBuffer = any> {
  readonly byteLength: number;
  readonly byteOffset: number;
  readonly [Symbol.toStringTag]: string;
  "\u0001open"?: never;
}
interface DataViewConstructor {
  readonly prototype: any;
  new (buffer: ArrayBuffer | SharedArrayBuffer, byteOffset?: number, byteLength?: number): DataView;
}
declare const DataView: DataViewConstructor;

interface TypedNumbers {
  readonly BYTES_PER_ELEMENT: number;
  readonly buffer: any;
  readonly byteLength: number;
  readonly byteOffset: number;
  at(index: number): number | undefined;
  copyWithin(target: number, start: number, end?: number): any;
  entries(): IterableIterator<[number, number]>;
  every(predicate: (value: number, index: number, array: any) => unknown, thisArg?: any): boolean;
  fill(value: number, start?: number, end?: number): any;
  filter(predicate: (value: number, index: number, array: any) => any, thisArg?: any): any;
  find(predicate: (value: number, index: number, obj: any) => boolean, thisArg?: any): number | undefined;
  findIndex(predicate: (value: number, index: number, obj: any) => boolean, thisArg?: any): number;
  findLast(predicate: (value: number, index: number, array: any) => unknown, thisArg?: any): number | undefined;
  findLastIndex(predicate: (value: number, index: number, array: any) => unknown, thisArg?: any): number;
  forEach(callbackfn: (value: number, index: number, array: any) => void, thisArg?: any): void;
  includes(searchElement: number, fromIndex?: number): boolean;
  indexOf(searchElement: number, fromIndex?: number): number;
  join(separator?: string): string;
  keys(): IterableIterator<number>;
  lastIndexOf(searchElement: number, fromIndex?: number): number;
  readonly length: number;
  map(callbackfn: (value: number, index: number, array: any) => number, thisArg?: any): any;
  reduce: any;
  reduceRight: any;
  reverse(): any;
  set(array: any, offset?: number): void;
  slice(start?: number, end?: number): any;
  some(predicate: (value: number, index: number, array: any) => unknown, thisArg?: any): boolean;
  sort(compareFn?: (a: number, b: number) => number): any;
  subarray(begin?: number, end?: number): any;
  toLocaleString(locales?: any, options?: any): string;
  toReversed(): any;
  toSorted(compareFn?: (a: number, b: number) => number): any;
  toString(): string;
  valueOf(): any;
  values(): IterableIterator<number>;
  with(index: number, value: number): any;
  [index: number]: number;
  [Symbol.iterator](): IterableIterator<number>;
}
interface TypedNumbersConstructor<T> {
  readonly prototype: any;
  readonly BYTES_PER_ELEMENT: number;
  new (length?: any, byteOffset?: number, byteLength?: number): T;
  from: any;
  of: any;
}
interface Int8Array<TArrayBuffer = any> extends TypedNumbers {
  readonly [Symbol.toStringTag]: "Int8Array";
}
declare const Int8Array: TypedNumbersConstructor<Int8Array>;
interface Uint8Array<TArrayBuffer = any> extends TypedNumbers {
  readonly [Symbol.toStringTag]: "Uint8Array";
}
declare const Uint8Array: TypedNumbersConstructor<Uint8Array>;
interface Uint8ClampedArray<TArrayBuffer = any> extends TypedNumbers {
  readonly [Symbol.toStringTag]: "Uint8ClampedArray";
}
declare const Uint8ClampedArray: TypedNumbersConstructor<Uint8ClampedArray>;
interface Int16Array<TArrayBuffer = any> extends TypedNumbers {
  readonly [Symbol.toStringTag]: "Int16Array";
}
declare const Int16Array: TypedNumbersConstructor<Int16Array>;
interface Uint16Array<TArrayBuffer = any> extends TypedNumbers {
  readonly [Symbol.toStringTag]: "Uint16Array";
}
declare const Uint16Array: TypedNumbersConstructor<Uint16Array>;
interface Int32Array<TArrayBuffer = any> extends TypedNumbers {
  readonly [Symbol.toStringTag]: "Int32Array";
}
declare const Int32Array: TypedNumbersConstructor<Int32Array>;
interface Uint32Array<TArrayBuffer = any> extends TypedNumbers {
  readonly [Symbol.toStringTag]: "Uint32Array";
}
declare const Uint32Array: TypedNumbersConstructor<Uint32Array>;
interface Float32Array<TArrayBuffer = any> extends TypedNumbers {
  readonly [Symbol.toStringTag]: "Float32Array";
}
declare const Float32Array: TypedNumbersConstructor<Float32Array>;
interface Float64Array<TArrayBuffer = any> extends TypedNumbers {
  readonly [Symbol.toStringTag]: "Float64Array";
}
declare const Float64Array: TypedNumbersConstructor<Float64Array>;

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
declare const Atomics: Atomics;

interface RegExpMatchArray extends Array<string> {
  0: string;
  index?: number;
  input?: string;
  groups?: { [key: string]: string };
  indices?: any;
}
interface RegExpExecArray extends Array<string> {
  0: string;
  index: number;
  input: string;
  groups?: { [key: string]: string };
  indices?: any;
}
interface TemplateStringsArray extends ReadonlyArray<string> {
  readonly raw: readonly string[];
}
interface RegExp {
  exec(string: string): RegExpExecArray | null;
  test(string: string): boolean;
  readonly source: string;
  readonly global: boolean;
  readonly ignoreCase: boolean;
  readonly multiline: boolean;
  readonly dotAll: boolean;
  readonly flags: string;
  readonly hasIndices: boolean;
  readonly sticky: boolean;
  readonly unicode: boolean;
  readonly unicodeSets: boolean;
  lastIndex: number;
  compile(pattern: string, flags?: string): any;
  [Symbol.match](string: string): RegExpMatchArray | null;
  [Symbol.matchAll](str: string): IterableIterator<RegExpExecArray>;
  [Symbol.replace]: any;
  [Symbol.search](string: string): number;
  [Symbol.split](string: string, limit?: number): string[];
}
interface RegExpConstructor {
  new (pattern: RegExp | string, flags?: string): RegExp;
  (pattern: RegExp | string, flags?: string): RegExp;
  readonly prototype: RegExp;
  readonly [Symbol.species]: any;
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
}
declare const RegExp: RegExpConstructor;

interface ArrayConstructor {
  new (...items: any[]): any;
  (...items: any[]): any;
  isArray: any;
  readonly prototype: any;
  from: any;
  of: any;
  fromAsync: any;
  readonly [Symbol.species]: any;
}
declare const Array: ArrayConstructor;

interface Date {
  "\u0001open"?: never;
  getTime(): number;
  toISOString(): string;
  toLocaleString(locales?: any, options?: any): string;
  valueOf(): number;
}
interface DateConstructor {
  new (value: number | string | Date): Date;
  new (): Date;
  new (
    year: number, monthIndex: number, date?: number, hours?: number, minutes?: number, seconds?: number, ms?: number
  ): Date;
  (): string;
  readonly prototype: Date;
  parse(s: string): number;
  UTC(
    year: number, monthIndex?: number, date?: number, hours?: number, minutes?: number, seconds?: number, ms?: number
  ): number;
  now(): number;
}
declare const Date: DateConstructor;

interface NumberFormatPart {
  type: string;
  value: string;
}
interface IntlOpen {
  resolvedOptions(): any;
  "\u0001open"?: never;
}
interface IntlNumberFormat extends IntlOpen {
  format(value: any): string;
  formatToParts(number?: any): NumberFormatPart[];
}
interface IntlConstructor<T> {
  new (locales?: any, options?: any): T;
  (locales?: any, options?: any): T;
  supportedLocalesOf(locales: any, options?: any): string[];
  readonly prototype: any;
}
interface IntlLocale {
  readonly baseName: string;
  "\u0001open"?: never;
}
interface DisplayNamesOptions {
  localeMatcher?: "lookup" | "best fit";
  style?: "long" | "short" | "narrow";
  type: "language" | "region" | "script" | "calendar" | "dateTimeField" | "currency";
  languageDisplay?: "dialect" | "standard";
  fallback?: "code" | "none";
}
interface IntlDisplayNames extends IntlOpen {
  of(code: string): string | undefined;
}
interface IntlOptionalConstructor<T> {
  new (locales?: any, options?: any): T;
  supportedLocalesOf(locales?: any, options?: any): string[];
  readonly prototype: any;
}
interface Intl {
  readonly Collator: IntlConstructor<IntlOpen>;
  readonly NumberFormat: IntlConstructor<IntlNumberFormat>;
  readonly DateTimeFormat: IntlConstructor<IntlOpen>;
  readonly PluralRules: IntlConstructor<IntlOpen>;
  readonly RelativeTimeFormat: IntlOptionalConstructor<IntlOpen>;
  readonly ListFormat: IntlOptionalConstructor<IntlOpen>;
  readonly Segmenter: IntlOptionalConstructor<IntlOpen>;
  readonly Locale: { new (tag: string | IntlLocale, options?: any): IntlLocale };
  readonly DisplayNames: {
    readonly prototype: any;
    new (locales: any, options: DisplayNamesOptions): IntlDisplayNames;
    supportedLocalesOf(locales?: any, options?: any): string[];
  };
  getCanonicalLocales(locale?: any): string[];
  supportedValuesOf(key: string): string[];
}
declare const Intl: Intl;
