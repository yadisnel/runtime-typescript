// `ArrayBuffer` (`contracts/language/api-typed-arrays.md`). The bytes are an array of `u8` that the buffer and its views
// share, and its length is the `byteLength` of the buffer (`contracts/layouts.md`): what makes the buffer shorter,
// or leaves it without bytes, is seen by each view.

import {
  bytesCheck,
  bytesCopy,
  bytesLength,
  bytesNew,
  bytesResize,
  bytesTake,
  type Handle,
  integer,
} from "./native.ts";

/** The greatest index of ECMAScript. */
export const MAX_INDEX = 9007199254740991;
/** The bytes that a buffer has at most, 8 GiB. */
const MAX_BYTES = 8589934592;

export function outOfRange(message: string): RangeError {
  const error = new RangeError(message);
  error.code = "ERR_INDEX_RANGE";
  return error;
}

export function detached(): TypeError {
  const error = new TypeError("The ArrayBuffer is detached or too short for the view");
  error.code = "ERR_DETACHED";
  return error;
}

/** `value` as an index: a whole number from 0 up. */
export function toIndex(value: number, what: string): number {
  const whole = integer(value);
  if (whole < 0 || whole > MAX_INDEX) {
    throw outOfRange(`Invalid ${what}: ${value}`);
  }
  return whole;
}

/** The position that `place` names among `length` elements, a negative one counted from the end. */
export function position(place: number, length: number): number {
  const whole = integer(place);
  if (whole < 0) {
    return length + whole > 0 ? length + whole : 0;
  }
  return whole < length ? whole : length;
}

/** Bytes with room for `room`, the first `length` of them in use and zero. */
function newBytes(length: number, room: number): Handle {
  if (room > MAX_BYTES) {
    throw outOfRange("Array buffer allocation failed");
  }
  const bytes = bytesNew(room);
  bytesResize(bytes, length);
  return bytes;
}

/** What `ArrayBuffer.isView` tells: `DataView` and the typed arrays extend it. */
export abstract class View {
  abstract get buffer(): ArrayBuffer;
  abstract get byteOffset(): number;
  abstract get byteLength(): number;
  /** The bytes of an element, 1 in a `DataView`. No program can name this member. */
  abstract width$(): number;
  /** A view of the same class with `byteLength` bytes of `buffer`. No program can name this member. */
  abstract over$(buffer: ArrayBuffer, byteOffset: number, byteLength: number): View;
}

/** Refuses what is no view: the type `ArrayBufferView` takes any object with its three members. */
export function checkView(given: unknown): void {
  if (!ArrayBuffer.isView(given)) {
    const error = new TypeError("The value is not a view of an ArrayBuffer");
    error.code = "ERR_INVALID_ARG_TYPE";
    throw error;
  }
}

export class ArrayBuffer {
  #bytes: Handle;
  #room: number;
  #isResizable: boolean;
  #isDetached: boolean = false;

  constructor(length = 0, options?: { maxByteLength?: number }) {
    const size = toIndex(length, "array buffer length");
    const most = options?.maxByteLength;
    this.#isResizable = most !== undefined;
    this.#room = most === undefined ? size : toIndex(most, "array buffer max length");
    if (size > this.#room) {
      throw outOfRange("Invalid array buffer max length");
    }
    this.#bytes = newBytes(size, this.#room);
  }

  static isView<Value>(value: Value): boolean {
    return value instanceof View;
  }

  /** The bytes of `buffer`, for its views. No program can name this member. */
  static bytesOf$(buffer: ArrayBuffer): Handle {
    return buffer.#bytes;
  }

  /** A buffer with `bytes`. No program can name this member. */
  static withBytes$(bytes: Handle): ArrayBuffer {
    const buffer = new ArrayBuffer(0);
    buffer.#bytes = bytes;
    buffer.#room = bytesLength(bytes);
    return buffer;
  }

  get [Symbol.toStringTag](): string {
    return "ArrayBuffer";
  }

  get byteLength(): number {
    return bytesLength(this.#bytes);
  }

  get maxByteLength(): number {
    return this.#isDetached ? 0 : this.#room;
  }

  get resizable(): boolean {
    return this.#isResizable;
  }

  get detached(): boolean {
    return this.#isDetached;
  }

  slice(start?: number, end?: number): ArrayBuffer {
    this.#check();
    const length = this.byteLength;
    const first = start === undefined ? 0 : position(start, length);
    const last = end === undefined ? length : position(end, length);
    const count = last > first ? last - first : 0;
    const made = newBytes(count, count);
    bytesCopy(made, 0, this.#bytes, first, count);
    return ArrayBuffer.withBytes$(made);
  }

  resize(newLength?: number): void {
    const length = newLength ?? 0;
    if (!this.#isResizable) {
      const error = new TypeError("The ArrayBuffer is not resizable");
      error.code = "ERR_NOT_RESIZABLE";
      throw error;
    }
    const size = toIndex(length, "array buffer length");
    this.#check();
    if (size > this.#room) {
      throw outOfRange(`Invalid array buffer length: ${length}`);
    }
    bytesCheck(this.#bytes);
    bytesResize(this.#bytes, size);
  }

  transfer(length?: number): ArrayBuffer {
    return this.#moved(length, this.#isResizable);
  }

  transferToFixedLength(length?: number): ArrayBuffer {
    return this.#moved(length, false);
  }

  #moved(length: number | undefined, isResizable: boolean): ArrayBuffer {
    const size = length === undefined ? this.byteLength : toIndex(length, "array buffer length");
    this.#check();
    const room = isResizable ? this.#room : size;
    if (size > room) {
      throw outOfRange("Invalid array buffer length");
    }
    // Before the bytes go to the new buffer, in every build: a Bytes would be left without them.
    bytesCheck(this.#bytes);
    const made = new ArrayBuffer(0);
    if (room <= this.#room) {
      bytesTake(made.#bytes, this.#bytes);
      bytesResize(made.#bytes, size);
    } else {
      made.#bytes = newBytes(size, room);
      bytesCopy(made.#bytes, 0, this.#bytes, 0, this.byteLength);
      bytesResize(this.#bytes, 0);
    }
    made.#room = room;
    made.#isResizable = isResizable;
    this.#isDetached = true;
    return made;
  }

  #check(): void {
    if (this.#isDetached) {
      throw detached();
    }
  }
}
