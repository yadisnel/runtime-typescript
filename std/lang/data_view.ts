// `DataView` (`contracts/language/api-typed-arrays.md`): numbers at any place of an `ArrayBuffer`, in either byte order. The
// kinds of number are those of `contracts/layouts.md`.

import { ArrayBuffer, detached, MAX_INDEX, outOfRange, toIndex, View } from "./array_buffer.ts";
import {
  type Handle,
  bytesGetBigint,
  bytesGetNumber,
  bytesLength,
  bytesSetBigint,
  bytesSetNumber,
  integer,
} from "./native.ts";

const INT8 = 0;
const UINT8 = 1;
const INT16 = 3;
const UINT16 = 4;
const INT32 = 5;
const UINT32 = 6;
const FLOAT16 = 7;
const FLOAT32 = 8;
const FLOAT64 = 9;
const BIGINT64 = 10;
const BIGUINT64 = 11;

export class DataView extends View {
  readonly #buffer: ArrayBuffer;
  readonly #bytes: Handle;
  readonly #start: number;
  /** How many bytes it has; `MAX_INDEX` when it goes up to the end of a resizable buffer. */
  readonly #size: number;

  constructor(buffer: ArrayBuffer, byteOffset?: number, byteLength?: number) {
    super();
    const start = byteOffset === undefined ? 0 : toIndex(byteOffset, "start offset");
    if (buffer.detached) {
      throw detached();
    }
    const room = buffer.byteLength;
    if (start > room) {
      throw outOfRange(`Start offset ${start} is outside the bounds of the buffer`);
    }
    if (byteLength === undefined) {
      this.#size = buffer.resizable ? MAX_INDEX : room - start;
    } else {
      this.#size = toIndex(byteLength, "DataView length");
      if (start + this.#size > room) {
        throw outOfRange(`Invalid DataView length ${byteLength}`);
      }
    }
    this.#buffer = buffer;
    this.#bytes = ArrayBuffer.bytesOf$(buffer);
    this.#start = start;
  }

  get [Symbol.toStringTag](): string {
    return "DataView";
  }

  override width$(): number {
    return 1;
  }

  override over$(buffer: ArrayBuffer, byteOffset: number, byteLength: number): View {
    return new DataView(buffer, byteOffset, byteLength);
  }

  override get buffer(): ArrayBuffer {
    return this.#buffer;
  }

  override get byteOffset(): number {
    this.#length();
    return this.#start;
  }

  override get byteLength(): number {
    return this.#length();
  }

  /** The bytes it has now, once they are known to be there. */
  #length(): number {
    const room = bytesLength(this.#bytes) - this.#start;
    const size = this.#size === MAX_INDEX ? room : this.#size;
    if (this.#buffer.detached || room < 0 || size > room) {
      throw detached();
    }
    return size;
  }

  /** The place in the bytes of a number of `width` bytes at `offset`. */
  #place(offset: number, width: number): number {
    const at = integer(offset);
    if (at < 0 || at > MAX_INDEX || at + width > this.#length()) {
      throw outOfRange("Offset is outside the bounds of the DataView");
    }
    return this.#start + at;
  }

  #number(kind: number, offset: number, width: number, isLittle?: boolean): number {
    return bytesGetNumber(this.#bytes, kind, this.#place(offset, width), isLittle === true);
  }

  #setNumber(kind: number, offset: number, width: number, value: number, isLittle?: boolean): void {
    bytesSetNumber(this.#bytes, kind, this.#place(offset, width), value, isLittle === true);
  }

  getInt8(offset: number): number {
    return this.#number(INT8, offset, 1);
  }

  setInt8(offset: number, value: number): void {
    this.#setNumber(INT8, offset, 1, value);
  }

  getUint8(offset: number): number {
    return this.#number(UINT8, offset, 1);
  }

  setUint8(offset: number, value: number): void {
    this.#setNumber(UINT8, offset, 1, value);
  }

  getInt16(offset: number, littleEndian?: boolean): number {
    return this.#number(INT16, offset, 2, littleEndian);
  }

  setInt16(offset: number, value: number, littleEndian?: boolean): void {
    this.#setNumber(INT16, offset, 2, value, littleEndian);
  }

  getUint16(offset: number, littleEndian?: boolean): number {
    return this.#number(UINT16, offset, 2, littleEndian);
  }

  setUint16(offset: number, value: number, littleEndian?: boolean): void {
    this.#setNumber(UINT16, offset, 2, value, littleEndian);
  }

  getInt32(offset: number, littleEndian?: boolean): number {
    return this.#number(INT32, offset, 4, littleEndian);
  }

  setInt32(offset: number, value: number, littleEndian?: boolean): void {
    this.#setNumber(INT32, offset, 4, value, littleEndian);
  }

  getUint32(offset: number, littleEndian?: boolean): number {
    return this.#number(UINT32, offset, 4, littleEndian);
  }

  setUint32(offset: number, value: number, littleEndian?: boolean): void {
    this.#setNumber(UINT32, offset, 4, value, littleEndian);
  }

  getFloat16(offset: number, littleEndian?: boolean): number {
    return this.#number(FLOAT16, offset, 2, littleEndian);
  }

  setFloat16(offset: number, value: number, littleEndian?: boolean): void {
    this.#setNumber(FLOAT16, offset, 2, value, littleEndian);
  }

  getFloat32(offset: number, littleEndian?: boolean): number {
    return this.#number(FLOAT32, offset, 4, littleEndian);
  }

  setFloat32(offset: number, value: number, littleEndian?: boolean): void {
    this.#setNumber(FLOAT32, offset, 4, value, littleEndian);
  }

  getFloat64(offset: number, littleEndian?: boolean): number {
    return this.#number(FLOAT64, offset, 8, littleEndian);
  }

  setFloat64(offset: number, value: number, littleEndian?: boolean): void {
    this.#setNumber(FLOAT64, offset, 8, value, littleEndian);
  }

  getBigInt64(offset: number, littleEndian?: boolean): bigint {
    return bytesGetBigint(this.#bytes, BIGINT64, this.#place(offset, 8), littleEndian === true);
  }

  setBigInt64(offset: number, value: bigint, littleEndian?: boolean): void {
    bytesSetBigint(this.#bytes, this.#place(offset, 8), value, littleEndian === true);
  }

  getBigUint64(offset: number, littleEndian?: boolean): bigint {
    return bytesGetBigint(this.#bytes, BIGUINT64, this.#place(offset, 8), littleEndian === true);
  }

  setBigUint64(offset: number, value: bigint, littleEndian?: boolean): void {
    bytesSetBigint(this.#bytes, this.#place(offset, 8), value, littleEndian === true);
  }
}
