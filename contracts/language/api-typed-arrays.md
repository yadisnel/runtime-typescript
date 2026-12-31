# Contract: `ArrayBuffer`, typed arrays and `DataView`

Binary data; `rt:bytes` adds zero-copy views.

`std/lang/array_buffer.ts` has `ArrayBuffer`, `std/lang/data_view.ts` has `DataView`, `std/lang/typed_array.ts` has what
the twelve typed arrays share, and `std/lang/typed_arrays.ts` has the twelve classes. A view whose buffer was transferred,
or is now too short for it, throws a `TypeError` `ERR_DETACHED` from its methods. `resize` of a buffer without
`maxByteLength` throws a `TypeError` `ERR_NOT_RESIZABLE`, and a length or an offset out of range a `RangeError`
`ERR_INDEX_RANGE`.

### `ArrayBuffer`

```ts
constructor(length: number, options?: { maxByteLength?: number });
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `ArrayBuffer.isView`

```ts
static isView(value: unknown): value is ArrayBufferView;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `ArrayBuffer.prototype.byteLength`

```ts
readonly byteLength: number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `ArrayBuffer.prototype.maxByteLength`

```ts
readonly maxByteLength: number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `ArrayBuffer.prototype.resizable`

```ts
readonly resizable: boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `ArrayBuffer.prototype.detached`

```ts
readonly detached: boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `ArrayBuffer.prototype.slice`

```ts
slice(start?: number, end?: number): ArrayBuffer;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `ArrayBuffer.prototype.resize`

```ts
resize(length: number): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `ArrayBuffer.prototype.transfer`

```ts
transfer(length?: number): ArrayBuffer;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `ArrayBuffer.prototype.transferToFixedLength`

```ts
transferToFixedLength(length?: number): ArrayBuffer;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Int8Array`

```ts
constructor(lengthOrSource?: number | ArrayBuffer | ArrayLike<number> | Iterable<number>, byteOffset?: number, length?: number);
```

Elements stored unboxed with their native width.

### `Uint8Array`

```ts
constructor(lengthOrSource?: number | ArrayBuffer | ArrayLike<number> | Iterable<number>, byteOffset?: number, length?: number);
```

Elements stored unboxed with their native width.

### `Uint8ClampedArray`

```ts
constructor(lengthOrSource?: number | ArrayBuffer | ArrayLike<number> | Iterable<number>, byteOffset?: number, length?: number);
```

Elements stored unboxed with their native width.

### `Int16Array`

```ts
constructor(lengthOrSource?: number | ArrayBuffer | ArrayLike<number> | Iterable<number>, byteOffset?: number, length?: number);
```

Elements stored unboxed with their native width.

### `Uint16Array`

```ts
constructor(lengthOrSource?: number | ArrayBuffer | ArrayLike<number> | Iterable<number>, byteOffset?: number, length?: number);
```

Elements stored unboxed with their native width.

### `Int32Array`

```ts
constructor(lengthOrSource?: number | ArrayBuffer | ArrayLike<number> | Iterable<number>, byteOffset?: number, length?: number);
```

Elements stored unboxed with their native width.

### `Uint32Array`

```ts
constructor(lengthOrSource?: number | ArrayBuffer | ArrayLike<number> | Iterable<number>, byteOffset?: number, length?: number);
```

Elements stored unboxed with their native width.

### `Float16Array`

```ts
constructor(lengthOrSource?: number | ArrayBuffer | ArrayLike<number> | Iterable<number>, byteOffset?: number, length?: number);
```

Elements stored unboxed with their native width.

### `Float32Array`

```ts
constructor(lengthOrSource?: number | ArrayBuffer | ArrayLike<number> | Iterable<number>, byteOffset?: number, length?: number);
```

Elements stored unboxed with their native width.

### `Float64Array`

```ts
constructor(lengthOrSource?: number | ArrayBuffer | ArrayLike<number> | Iterable<number>, byteOffset?: number, length?: number);
```

Elements stored unboxed with their native width.

### `BigInt64Array`

```ts
constructor(lengthOrSource?: number | ArrayBuffer | ArrayLike<bigint> | Iterable<bigint>, byteOffset?: number, length?: number);
```

Elements stored unboxed with their native width.

### `BigUint64Array`

```ts
constructor(lengthOrSource?: number | ArrayBuffer | ArrayLike<bigint> | Iterable<bigint>, byteOffset?: number, length?: number);
```

Elements stored unboxed with their native width.

### `TypedArray.of`

```ts
static of(...items: T[]): TypedArray;
```

An array of the class it is called on, with those elements. `T` is `bigint` in `BigInt64Array` and `BigUint64Array`, and
`number` in the others.

### `TypedArray.from`

```ts
static from<U = T>(source: Iterable<U> | ArrayLike<U>, map?: (value: U, index: number) => T): TypedArray;
```

An array of the class it is called on. Every value of `source` is read before the first call of `map`.

### `TypedArray.BYTES_PER_ELEMENT`

```ts
static readonly BYTES_PER_ELEMENT: number;
readonly BYTES_PER_ELEMENT: number;
```

The bytes of an element, in the class and in its arrays.

### `TypedArray.prototype.at`

```ts
at(...args: TypedArrayArgs<"at">): TypedArrayResult<"at">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.copyWithin`

```ts
copyWithin(...args: TypedArrayArgs<"copyWithin">): TypedArrayResult<"copyWithin">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.entries`

```ts
entries(...args: TypedArrayArgs<"entries">): TypedArrayResult<"entries">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.every`

```ts
every(...args: TypedArrayArgs<"every">): TypedArrayResult<"every">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.fill`

```ts
fill(...args: TypedArrayArgs<"fill">): TypedArrayResult<"fill">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.filter`

```ts
filter(...args: TypedArrayArgs<"filter">): TypedArrayResult<"filter">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.find`

```ts
find(...args: TypedArrayArgs<"find">): TypedArrayResult<"find">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.findIndex`

```ts
findIndex(...args: TypedArrayArgs<"findIndex">): TypedArrayResult<"findIndex">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.findLast`

```ts
findLast(...args: TypedArrayArgs<"findLast">): TypedArrayResult<"findLast">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.findLastIndex`

```ts
findLastIndex(...args: TypedArrayArgs<"findLastIndex">): TypedArrayResult<"findLastIndex">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.forEach`

```ts
forEach(...args: TypedArrayArgs<"forEach">): TypedArrayResult<"forEach">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.includes`

```ts
includes(...args: TypedArrayArgs<"includes">): TypedArrayResult<"includes">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.indexOf`

```ts
indexOf(...args: TypedArrayArgs<"indexOf">): TypedArrayResult<"indexOf">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.join`

```ts
join(...args: TypedArrayArgs<"join">): TypedArrayResult<"join">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.keys`

```ts
keys(...args: TypedArrayArgs<"keys">): TypedArrayResult<"keys">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.lastIndexOf`

```ts
lastIndexOf(...args: TypedArrayArgs<"lastIndexOf">): TypedArrayResult<"lastIndexOf">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.map`

```ts
map(...args: TypedArrayArgs<"map">): TypedArrayResult<"map">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.reduce`

```ts
reduce(...args: TypedArrayArgs<"reduce">): TypedArrayResult<"reduce">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.reduceRight`

```ts
reduceRight(...args: TypedArrayArgs<"reduceRight">): TypedArrayResult<"reduceRight">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.reverse`

```ts
reverse(...args: TypedArrayArgs<"reverse">): TypedArrayResult<"reverse">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.set`

```ts
set(...args: TypedArrayArgs<"set">): TypedArrayResult<"set">;
```

Same signature as the `Array` method of the same name with the element type of the array, plus `set(source, offset)` and `subarray(begin, end)` as in ECMAScript.

### `TypedArray.prototype.slice`

```ts
slice(...args: TypedArrayArgs<"slice">): TypedArrayResult<"slice">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.some`

```ts
some(...args: TypedArrayArgs<"some">): TypedArrayResult<"some">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.sort`

```ts
sort(...args: TypedArrayArgs<"sort">): TypedArrayResult<"sort">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.subarray`

```ts
subarray(...args: TypedArrayArgs<"subarray">): TypedArrayResult<"subarray">;
```

Same signature as the `Array` method of the same name with the element type of the array, plus `set(source, offset)` and `subarray(begin, end)` as in ECMAScript.

### `TypedArray.prototype.toLocaleString`

```ts
toLocaleString(...args: TypedArrayArgs<"toLocaleString">): TypedArrayResult<"toLocaleString">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.toReversed`

```ts
toReversed(...args: TypedArrayArgs<"toReversed">): TypedArrayResult<"toReversed">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.toSorted`

```ts
toSorted(...args: TypedArrayArgs<"toSorted">): TypedArrayResult<"toSorted">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.toString`

```ts
toString(...args: TypedArrayArgs<"toString">): TypedArrayResult<"toString">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.values`

```ts
values(...args: TypedArrayArgs<"values">): TypedArrayResult<"values">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.with`

```ts
with(...args: TypedArrayArgs<"with">): TypedArrayResult<"with">;
```

Same signature as the `Array` method of the same name with the element type of the array.

### `TypedArray.prototype.buffer`

```ts
readonly buffer: ArrayBuffer;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `TypedArray.prototype.byteOffset`

```ts
readonly byteOffset: number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `TypedArray.prototype.byteLength`

```ts
readonly byteLength: number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `TypedArray.prototype.length`

```ts
readonly length: number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Uint8Array.fromBase64`

```ts
static fromBase64(s: string, options?: { alphabet?: "base64" | "base64url"; lastChunkHandling?: "loose" | "strict" | "stop-before-partial" }): Uint8Array;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Uint8Array.fromHex`

```ts
static fromHex(s: string): Uint8Array;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Uint8Array.prototype.toBase64`

```ts
toBase64(options?: { alphabet?: "base64" | "base64url"; omitPadding?: boolean }): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Uint8Array.prototype.toHex`

```ts
toHex(): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Uint8Array.prototype.setFromBase64`

```ts
setFromBase64(s: string, options?: { alphabet?: "base64" | "base64url"; lastChunkHandling?: "loose" | "strict" | "stop-before-partial" }): { read: number; written: number };
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Uint8Array.prototype.setFromHex`

```ts
setFromHex(s: string): { read: number; written: number };
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView`

```ts
constructor(buffer: ArrayBuffer, byteOffset?: number, byteLength?: number);
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.getInt8`

```ts
getInt8(offset: number, littleEndian?: boolean): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.setInt8`

```ts
setInt8(offset: number, value: number, littleEndian?: boolean): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.getUint8`

```ts
getUint8(offset: number, littleEndian?: boolean): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.setUint8`

```ts
setUint8(offset: number, value: number, littleEndian?: boolean): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.getInt16`

```ts
getInt16(offset: number, littleEndian?: boolean): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.setInt16`

```ts
setInt16(offset: number, value: number, littleEndian?: boolean): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.getUint16`

```ts
getUint16(offset: number, littleEndian?: boolean): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.setUint16`

```ts
setUint16(offset: number, value: number, littleEndian?: boolean): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.getInt32`

```ts
getInt32(offset: number, littleEndian?: boolean): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.setInt32`

```ts
setInt32(offset: number, value: number, littleEndian?: boolean): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.getUint32`

```ts
getUint32(offset: number, littleEndian?: boolean): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.setUint32`

```ts
setUint32(offset: number, value: number, littleEndian?: boolean): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.getFloat16`

```ts
getFloat16(offset: number, littleEndian?: boolean): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.setFloat16`

```ts
setFloat16(offset: number, value: number, littleEndian?: boolean): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.getFloat32`

```ts
getFloat32(offset: number, littleEndian?: boolean): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.setFloat32`

```ts
setFloat32(offset: number, value: number, littleEndian?: boolean): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.getFloat64`

```ts
getFloat64(offset: number, littleEndian?: boolean): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.setFloat64`

```ts
setFloat64(offset: number, value: number, littleEndian?: boolean): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.getBigInt64`

```ts
getBigInt64(offset: number, littleEndian?: boolean): bigint;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.setBigInt64`

```ts
setBigInt64(offset: number, value: bigint, littleEndian?: boolean): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.getBigUint64`

```ts
getBigUint64(offset: number, littleEndian?: boolean): bigint;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `DataView.prototype.setBigUint64`

```ts
setBigUint64(offset: number, value: bigint, littleEndian?: boolean): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.
