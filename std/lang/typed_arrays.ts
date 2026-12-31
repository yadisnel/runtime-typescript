// The twelve classes of typed arrays (`contracts/language/api-typed-arrays.md`). The first type argument of `TypedArray` is
// the number that `contracts/layouts.md` gives to the elements of the class.

import { ArrayBuffer } from "./array_buffer.ts";
import type { Sized } from "./iterator.ts";
import {
  type Handle,
  bytesCopy,
  bytesFromBase64,
  bytesFromHex,
  bytesLength,
  bytesNew,
  bytesToBase64,
  bytesToHex,
  retyped,
} from "./native.ts";
import { bigintElement, numberElement, TypedArray, valuesFrom, valuesLike } from "./typed_array.ts";

/** The letters of a base64 text. */
type Alphabet = "base64" | "base64url";
/** What to do with the last characters of a base64 text when they are fewer than four. */
type LastChunk = "loose" | "strict" | "stop-before-partial";

interface DecodeOptions {
  alphabet?: Alphabet;
  lastChunkHandling?: LastChunk;
}

/** What a text gave: the characters read and the bytes written. */
interface Progress {
  read: number;
  written: number;
}

/** Decodes `text` into `bytes`; what `bytesFromBase64` gives. */
function decode(bytes: Handle, text: string, options?: DecodeOptions): number {
  const isUrl = options?.alphabet === "base64url";
  const last = options?.lastChunkHandling ?? "loose";
  return bytesFromBase64(bytes, text, isUrl, last === "loose" ? 0 : last === "strict" ? 1 : 2);
}

function malformed(kind: string, code: string, at: number): SyntaxError {
  const error = new SyntaxError(`Malformed ${kind} text at character ${at}`);
  error.code = code;
  return error;
}

/** `read`, the result of decoding a base64 text, unless the text is malformed. */
function readBase64(read: number): number {
  if (read < 0) {
    throw malformed("base64", "ERR_BASE64", -1 - read);
  }
  return read;
}

/** `read`, the result of decoding a hexadecimal text, unless the text is malformed. */
function readHex(read: number): number {
  if (read < 0) {
    throw malformed("hexadecimal", "ERR_HEX", -1 - read);
  }
  return read;
}

/** An array of whole numbers of 8 bits with sign. */
export class Int8Array extends TypedArray<0, number> {
  static readonly BYTES_PER_ELEMENT = 1;

  static of(...items: number[]): Int8Array {
    return new Int8Array(items);
  }

  static from<U = number>(
    source: Iterable<U>,
    map?: (value: U, index: number) => number,
  ): Int8Array {
    return new Int8Array(valuesFrom<U, number>(source, map, numberElement));
  }

  static from$like<U = number>(
    source: Sized,
    map?: (value: U, index: number) => number,
  ): Int8Array {
    return new Int8Array(valuesLike<U, number>(source, map, numberElement));
  }

  get [Symbol.toStringTag](): string {
    return "Int8Array";
  }

  protected make$(length: number): this {
    return retyped<Int8Array, this>(new Int8Array(length));
  }

  protected like$(source: Sized): this {
    return retyped<Int8Array, this>(Int8Array.from$like(source));
  }

  protected view$(buffer: ArrayBuffer, byteOffset: number, length?: number): this {
    return retyped<Int8Array, this>(new Int8Array(buffer, byteOffset, length));
  }
}

/** An array of whole numbers of 8 bits. */
export class Uint8Array extends TypedArray<1, number> {
  static readonly BYTES_PER_ELEMENT = 1;

  static of(...items: number[]): Uint8Array {
    return new Uint8Array(items);
  }

  static from<U = number>(
    source: Iterable<U>,
    map?: (value: U, index: number) => number,
  ): Uint8Array {
    return new Uint8Array(valuesFrom<U, number>(source, map, numberElement));
  }

  static from$like<U = number>(
    source: Sized,
    map?: (value: U, index: number) => number,
  ): Uint8Array {
    return new Uint8Array(valuesLike<U, number>(source, map, numberElement));
  }

  static fromBase64(text: string, options?: DecodeOptions): Uint8Array {
    // Four characters make three bytes, and the text has no more bytes than characters.
    const bytes = bytesNew(text.length);
    readBase64(decode(bytes, text, options));
    return new Uint8Array(ArrayBuffer.withBytes$(bytes));
  }

  static fromHex(text: string): Uint8Array {
    const bytes = bytesNew(text.length / 2);
    readHex(bytesFromHex(bytes, text));
    return new Uint8Array(ArrayBuffer.withBytes$(bytes));
  }

  toBase64(options?: { alphabet?: Alphabet; omitPadding?: boolean }): string {
    const end = this.byteOffset + this.checkedLength$();
    const isUrl = options?.alphabet === "base64url";
    const isPadded = options?.omitPadding !== true;
    return bytesToBase64(ArrayBuffer.bytesOf$(this.buffer), this.byteOffset, end, isUrl, isPadded);
  }

  toHex(): string {
    const end = this.byteOffset + this.checkedLength$();
    return bytesToHex(ArrayBuffer.bytesOf$(this.buffer), this.byteOffset, end);
  }

  setFromBase64(text: string, options?: DecodeOptions): Progress {
    const bytes = bytesNew(this.checkedLength$());
    const read = decode(bytes, text, options);
    const written = this.#start(bytes);
    return { read: readBase64(read), written };
  }

  setFromHex(text: string): Progress {
    const bytes = bytesNew(this.checkedLength$());
    const read = bytesFromHex(bytes, text);
    const written = this.#start(bytes);
    return { read: readHex(read), written };
  }

  /** Copies `bytes` to the start of the array, and gives how many there are. */
  #start(bytes: Handle): number {
    const written = bytesLength(bytes);
    bytesCopy(ArrayBuffer.bytesOf$(this.buffer), this.byteOffset, bytes, 0, written);
    return written;
  }

  get [Symbol.toStringTag](): string {
    return "Uint8Array";
  }

  protected make$(length: number): this {
    return retyped<Uint8Array, this>(new Uint8Array(length));
  }

  protected like$(source: Sized): this {
    return retyped<Uint8Array, this>(Uint8Array.from$like(source));
  }

  protected view$(buffer: ArrayBuffer, byteOffset: number, length?: number): this {
    return retyped<Uint8Array, this>(new Uint8Array(buffer, byteOffset, length));
  }
}

/** An array of whole numbers from 0 to 255: a write takes the nearest one. */
export class Uint8ClampedArray extends TypedArray<2, number> {
  static readonly BYTES_PER_ELEMENT = 1;

  static of(...items: number[]): Uint8ClampedArray {
    return new Uint8ClampedArray(items);
  }

  static from<U = number>(
    source: Iterable<U>,
    map?: (value: U, index: number) => number,
  ): Uint8ClampedArray {
    return new Uint8ClampedArray(valuesFrom<U, number>(source, map, numberElement));
  }

  static from$like<U = number>(
    source: Sized,
    map?: (value: U, index: number) => number,
  ): Uint8ClampedArray {
    return new Uint8ClampedArray(valuesLike<U, number>(source, map, numberElement));
  }

  get [Symbol.toStringTag](): string {
    return "Uint8ClampedArray";
  }

  protected make$(length: number): this {
    return retyped<Uint8ClampedArray, this>(new Uint8ClampedArray(length));
  }

  protected like$(source: Sized): this {
    return retyped<Uint8ClampedArray, this>(Uint8ClampedArray.from$like(source));
  }

  protected view$(buffer: ArrayBuffer, byteOffset: number, length?: number): this {
    return retyped<Uint8ClampedArray, this>(new Uint8ClampedArray(buffer, byteOffset, length));
  }
}

/** An array of whole numbers of 16 bits with sign. */
export class Int16Array extends TypedArray<3, number> {
  static readonly BYTES_PER_ELEMENT = 2;

  static of(...items: number[]): Int16Array {
    return new Int16Array(items);
  }

  static from<U = number>(
    source: Iterable<U>,
    map?: (value: U, index: number) => number,
  ): Int16Array {
    return new Int16Array(valuesFrom<U, number>(source, map, numberElement));
  }

  static from$like<U = number>(
    source: Sized,
    map?: (value: U, index: number) => number,
  ): Int16Array {
    return new Int16Array(valuesLike<U, number>(source, map, numberElement));
  }

  get [Symbol.toStringTag](): string {
    return "Int16Array";
  }

  protected make$(length: number): this {
    return retyped<Int16Array, this>(new Int16Array(length));
  }

  protected like$(source: Sized): this {
    return retyped<Int16Array, this>(Int16Array.from$like(source));
  }

  protected view$(buffer: ArrayBuffer, byteOffset: number, length?: number): this {
    return retyped<Int16Array, this>(new Int16Array(buffer, byteOffset, length));
  }
}

/** An array of whole numbers of 16 bits. */
export class Uint16Array extends TypedArray<4, number> {
  static readonly BYTES_PER_ELEMENT = 2;

  static of(...items: number[]): Uint16Array {
    return new Uint16Array(items);
  }

  static from<U = number>(
    source: Iterable<U>,
    map?: (value: U, index: number) => number,
  ): Uint16Array {
    return new Uint16Array(valuesFrom<U, number>(source, map, numberElement));
  }

  static from$like<U = number>(
    source: Sized,
    map?: (value: U, index: number) => number,
  ): Uint16Array {
    return new Uint16Array(valuesLike<U, number>(source, map, numberElement));
  }

  get [Symbol.toStringTag](): string {
    return "Uint16Array";
  }

  protected make$(length: number): this {
    return retyped<Uint16Array, this>(new Uint16Array(length));
  }

  protected like$(source: Sized): this {
    return retyped<Uint16Array, this>(Uint16Array.from$like(source));
  }

  protected view$(buffer: ArrayBuffer, byteOffset: number, length?: number): this {
    return retyped<Uint16Array, this>(new Uint16Array(buffer, byteOffset, length));
  }
}

/** An array of whole numbers of 32 bits with sign. */
export class Int32Array extends TypedArray<5, number> {
  static readonly BYTES_PER_ELEMENT = 4;

  static of(...items: number[]): Int32Array {
    return new Int32Array(items);
  }

  static from<U = number>(
    source: Iterable<U>,
    map?: (value: U, index: number) => number,
  ): Int32Array {
    return new Int32Array(valuesFrom<U, number>(source, map, numberElement));
  }

  static from$like<U = number>(
    source: Sized,
    map?: (value: U, index: number) => number,
  ): Int32Array {
    return new Int32Array(valuesLike<U, number>(source, map, numberElement));
  }

  get [Symbol.toStringTag](): string {
    return "Int32Array";
  }

  protected make$(length: number): this {
    return retyped<Int32Array, this>(new Int32Array(length));
  }

  protected like$(source: Sized): this {
    return retyped<Int32Array, this>(Int32Array.from$like(source));
  }

  protected view$(buffer: ArrayBuffer, byteOffset: number, length?: number): this {
    return retyped<Int32Array, this>(new Int32Array(buffer, byteOffset, length));
  }
}

/** An array of whole numbers of 32 bits. */
export class Uint32Array extends TypedArray<6, number> {
  static readonly BYTES_PER_ELEMENT = 4;

  static of(...items: number[]): Uint32Array {
    return new Uint32Array(items);
  }

  static from<U = number>(
    source: Iterable<U>,
    map?: (value: U, index: number) => number,
  ): Uint32Array {
    return new Uint32Array(valuesFrom<U, number>(source, map, numberElement));
  }

  static from$like<U = number>(
    source: Sized,
    map?: (value: U, index: number) => number,
  ): Uint32Array {
    return new Uint32Array(valuesLike<U, number>(source, map, numberElement));
  }

  get [Symbol.toStringTag](): string {
    return "Uint32Array";
  }

  protected make$(length: number): this {
    return retyped<Uint32Array, this>(new Uint32Array(length));
  }

  protected like$(source: Sized): this {
    return retyped<Uint32Array, this>(Uint32Array.from$like(source));
  }

  protected view$(buffer: ArrayBuffer, byteOffset: number, length?: number): this {
    return retyped<Uint32Array, this>(new Uint32Array(buffer, byteOffset, length));
  }
}

/** An array of floating point numbers of 16 bits. */
export class Float16Array extends TypedArray<7, number> {
  static readonly BYTES_PER_ELEMENT = 2;

  static of(...items: number[]): Float16Array {
    return new Float16Array(items);
  }

  static from<U = number>(
    source: Iterable<U>,
    map?: (value: U, index: number) => number,
  ): Float16Array {
    return new Float16Array(valuesFrom<U, number>(source, map, numberElement));
  }

  static from$like<U = number>(
    source: Sized,
    map?: (value: U, index: number) => number,
  ): Float16Array {
    return new Float16Array(valuesLike<U, number>(source, map, numberElement));
  }

  get [Symbol.toStringTag](): string {
    return "Float16Array";
  }

  protected make$(length: number): this {
    return retyped<Float16Array, this>(new Float16Array(length));
  }

  protected like$(source: Sized): this {
    return retyped<Float16Array, this>(Float16Array.from$like(source));
  }

  protected view$(buffer: ArrayBuffer, byteOffset: number, length?: number): this {
    return retyped<Float16Array, this>(new Float16Array(buffer, byteOffset, length));
  }
}

/** An array of floating point numbers of 32 bits. */
export class Float32Array extends TypedArray<8, number> {
  static readonly BYTES_PER_ELEMENT = 4;

  static of(...items: number[]): Float32Array {
    return new Float32Array(items);
  }

  static from<U = number>(
    source: Iterable<U>,
    map?: (value: U, index: number) => number,
  ): Float32Array {
    return new Float32Array(valuesFrom<U, number>(source, map, numberElement));
  }

  static from$like<U = number>(
    source: Sized,
    map?: (value: U, index: number) => number,
  ): Float32Array {
    return new Float32Array(valuesLike<U, number>(source, map, numberElement));
  }

  get [Symbol.toStringTag](): string {
    return "Float32Array";
  }

  protected make$(length: number): this {
    return retyped<Float32Array, this>(new Float32Array(length));
  }

  protected like$(source: Sized): this {
    return retyped<Float32Array, this>(Float32Array.from$like(source));
  }

  protected view$(buffer: ArrayBuffer, byteOffset: number, length?: number): this {
    return retyped<Float32Array, this>(new Float32Array(buffer, byteOffset, length));
  }
}

/** An array of floating point numbers of 64 bits. */
export class Float64Array extends TypedArray<9, number> {
  static readonly BYTES_PER_ELEMENT = 8;

  static of(...items: number[]): Float64Array {
    return new Float64Array(items);
  }

  static from<U = number>(
    source: Iterable<U>,
    map?: (value: U, index: number) => number,
  ): Float64Array {
    return new Float64Array(valuesFrom<U, number>(source, map, numberElement));
  }

  static from$like<U = number>(
    source: Sized,
    map?: (value: U, index: number) => number,
  ): Float64Array {
    return new Float64Array(valuesLike<U, number>(source, map, numberElement));
  }

  get [Symbol.toStringTag](): string {
    return "Float64Array";
  }

  protected make$(length: number): this {
    return retyped<Float64Array, this>(new Float64Array(length));
  }

  protected like$(source: Sized): this {
    return retyped<Float64Array, this>(Float64Array.from$like(source));
  }

  protected view$(buffer: ArrayBuffer, byteOffset: number, length?: number): this {
    return retyped<Float64Array, this>(new Float64Array(buffer, byteOffset, length));
  }
}

/** An array of whole numbers of 64 bits with sign, as `bigint`. */
export class BigInt64Array extends TypedArray<10, bigint> {
  static readonly BYTES_PER_ELEMENT = 8;

  static of(...items: bigint[]): BigInt64Array {
    return new BigInt64Array(items);
  }

  static from<U = bigint>(
    source: Iterable<U>,
    map?: (value: U, index: number) => bigint,
  ): BigInt64Array {
    return new BigInt64Array(valuesFrom<U, bigint>(source, map, bigintElement));
  }

  static from$like<U = bigint>(
    source: Sized,
    map?: (value: U, index: number) => bigint,
  ): BigInt64Array {
    return new BigInt64Array(valuesLike<U, bigint>(source, map, bigintElement));
  }

  get [Symbol.toStringTag](): string {
    return "BigInt64Array";
  }

  protected make$(length: number): this {
    return retyped<BigInt64Array, this>(new BigInt64Array(length));
  }

  protected like$(source: Sized): this {
    return retyped<BigInt64Array, this>(BigInt64Array.from$like(source));
  }

  protected view$(buffer: ArrayBuffer, byteOffset: number, length?: number): this {
    return retyped<BigInt64Array, this>(new BigInt64Array(buffer, byteOffset, length));
  }
}

/** An array of whole numbers of 64 bits, as `bigint`. */
export class BigUint64Array extends TypedArray<11, bigint> {
  static readonly BYTES_PER_ELEMENT = 8;

  static of(...items: bigint[]): BigUint64Array {
    return new BigUint64Array(items);
  }

  static from<U = bigint>(
    source: Iterable<U>,
    map?: (value: U, index: number) => bigint,
  ): BigUint64Array {
    return new BigUint64Array(valuesFrom<U, bigint>(source, map, bigintElement));
  }

  static from$like<U = bigint>(
    source: Sized,
    map?: (value: U, index: number) => bigint,
  ): BigUint64Array {
    return new BigUint64Array(valuesLike<U, bigint>(source, map, bigintElement));
  }

  get [Symbol.toStringTag](): string {
    return "BigUint64Array";
  }

  protected make$(length: number): this {
    return retyped<BigUint64Array, this>(new BigUint64Array(length));
  }

  protected like$(source: Sized): this {
    return retyped<BigUint64Array, this>(BigUint64Array.from$like(source));
  }

  protected view$(buffer: ArrayBuffer, byteOffset: number, length?: number): this {
    return retyped<BigUint64Array, this>(new BigUint64Array(buffer, byteOffset, length));
  }
}
