// The exports of `rt:bytes` as its contracts declare them, for the programs of the suites until `std/bytes` exists.

export declare function constantTimeEquals(a: Bytes | Uint8Array, b: Bytes | Uint8Array): boolean;

export declare class Bytes {
  private constructor();
  static from(src: Uint8Array | ArrayBuffer | string | readonly u8[]): Bytes;
  static view(src: Uint8Array): Bytes;
  static concat(parts: readonly Bytes[]): Bytes;
  static empty(): Bytes;
  readonly length: i64;
  at(i: i64): u8;
  slice(start?: i64, end?: i64): Bytes;
  equals(o: Bytes): boolean;
  compare(o: Bytes): i32;
  indexOf(needle: Bytes | u8, from?: i64): i64;
  startsWith(p: Bytes): boolean;
  endsWith(p: Bytes): boolean;
  split(sep: u8 | Bytes): Bytes[];
  toUint8Array(): Uint8Array<ArrayBuffer>;
  asUint8Array(): Readonly<Uint8Array>;
  toText(fatal?: boolean): string;
  toHex(): string;
  toBase64(url?: boolean): string;
}

export declare class BytesMut {
  constructor(capacity?: i64);
  readonly length: i64;
  readonly capacity: i64;
  push(b: u8): void;
  append(b: Bytes | Uint8Array | string): void;
  reserve(n: i64): void;
  clear(): void;
  truncate(n: i64): void;
  set(i: i64, b: u8): void;
  freeze(): Bytes;
  splitTo(n: i64): Bytes;
}

export declare class Reader {
  constructor(src: Bytes);
  readonly remaining: i64;
  position: i64;
  u8(): u8;
  i8(): i32;
  u16le(): u32;
  u16be(): u32;
  i16le(): i32;
  i16be(): i32;
  u32le(): u32;
  u32be(): u32;
  i32le(): i32;
  i32be(): i32;
  u64le(): u64;
  u64be(): u64;
  i64le(): i64;
  i64be(): i64;
  f32le(): f32;
  f32be(): f32;
  f64le(): f64;
  f64be(): f64;
  varU64(): u64;
  varI64(): i64;
  bytes(n: i64): Bytes;
  text(n: i64): string;
  skip(n: i64): void;
}

export declare class Writer {
  constructor(capacity?: i64);
  u8(v: u8): void;
  i8(v: i32): void;
  u16le(v: u32): void;
  u16be(v: u32): void;
  i16le(v: i32): void;
  i16be(v: i32): void;
  u32le(v: u32): void;
  u32be(v: u32): void;
  i32le(v: i32): void;
  i32be(v: i32): void;
  u64le(v: u64): void;
  u64be(v: u64): void;
  i64le(v: i64): void;
  i64be(v: i64): void;
  f32le(v: f32): void;
  f32be(v: f32): void;
  f64le(v: f64): void;
  f64be(v: f64): void;
  varU64(v: u64): void;
  varI64(v: i64): void;
  bytes(b: Bytes | Uint8Array): void;
  text(s: string): i64;
  readonly length: i64;
  finish(): Bytes;
}
