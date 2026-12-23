// What `rt:bytes` asks of the compiler and of the runtime (024). No program imports this file. A `Handle` is an array of
// `u8` of the runtime, and no place is checked. `Kind` is the number of a class of typed arrays (010
// `contracts/layouts.md`), whose elements are read and written at any byte.

export interface Handle {
  readonly handle$: never;
}

/** The low bits of an integer as another integer. */
export declare function wrapped<T, U>(value: T): U;
export declare function numberOf(value: i64): number;
export declare function wholeOf(value: number): i64;

/** The element of a `Kind` at the byte `at`; `isBig`, a literal, says that its first byte is the highest. */
export declare function bytesRead<Kind, T>(bytes: Handle, at: i64, isBig: boolean): T;
export declare function bytesWrite<Kind, T>(bytes: Handle, at: i64, value: T, isBig: boolean): void;
/** Bytes with room for `capacity`, none in use. */
export declare function bytesNew(capacity: i64): Handle;
export declare function bytesResize(bytes: Handle, length: i64): void;
export declare function bytesCopy(
  to: Handle,
  place: i64,
  from: Handle,
  start: i64,
  length: i64,
): void;

/** The bytes that a typed array sees, those before its first one too. */
export declare function bytesOf(array: Uint8Array): Handle;
/** The bytes of an array of `u8`. */
export declare function bytesOfList(list: readonly u8[]): Handle;
/** Gives `bytes` to a buffer without any, which shares them. */
export declare function bytesShare(buffer: ArrayBuffer, bytes: Handle): void;
/** Says that nobody writes `bytes` any more: a development build throws at the next write. */
export declare function bytesProtect(bytes: Handle): void;

/** -1, 0 or 1, as the bytes from `start` to `end` go before those of `other`, are the same or go after. */
export declare function bytesCompare(
  bytes: Handle,
  start: i64,
  end: i64,
  other: Handle,
  from: i64,
  to: i64,
): i32;
/** The place of the bytes of `other` in `bytes`, or -1. */
export declare function bytesIndexOf(
  bytes: Handle,
  start: i64,
  end: i64,
  other: Handle,
  from: i64,
  to: i64,
): i64;
export declare function bytesIndexOfByte(bytes: Handle, start: i64, end: i64, byte: u8): i64;
/** Whether `length` bytes are the same, in a time that they do not change. */
export declare function bytesSame(
  bytes: Handle,
  start: i64,
  other: Handle,
  from: i64,
  length: i64,
): boolean;
export declare function bytesToText(bytes: Handle, start: i64, end: i64, isFatal: boolean): string;
/** How many bytes a text has in UTF-8. */
export declare function bytesInText(text: string): i64;
/** Writes a text in UTF-8, with U+FFFD for each surrogate without its pair. */
export declare function bytesPutText(bytes: Handle, place: i64, text: string): void;
export declare function bytesToHex(bytes: Handle, start: i64, end: i64): string;
export declare function bytesToBase64(
  bytes: Handle,
  start: i64,
  end: i64,
  isUrl: boolean,
  isPadded: boolean,
): string;
