// The two forms of an ECDSA signature: the DER of `rt:crypto`, and the two numbers one after the other of a JWT (RFC
// 7518, section 3.4).

import { Bytes } from "../bytes/bytes.ts";
import { wholeOf, wrapped } from "../bytes/native.ts";
import { Reader } from "../bytes/reader.ts";
import { Writer } from "../bytes/writer.ts";

const SEQUENCE = 0x30;
const INTEGER = 0x02;
const HIGH_BIT = 0x80;

/** A length under 128, as DER writes it. */
function byteOf(length: i64): u8 {
  return wrapped<i64, u8>(length);
}

/** The next number of a signature in DER, in `size` bytes. */
function putNumber(reader: Reader, size: i64, to: Writer): void {
  reader.u8();
  const bytes = reader.bytes(reader.u8());
  const extra: i64 = bytes.length > size ? bytes.length - size : 0;
  for (let length = bytes.length - extra; length < size; length += 1) {
    to.u8(0);
  }
  to.bytes(bytes.slice(extra));
}

/** The two numbers of the signature `der`, which `rt:crypto` made, of `size` bytes each. */
export function rawOfDer(der: Bytes, size: i64): Bytes {
  const reader = new Reader(der);
  // The sequence and its length, which is under 128 for the curves there are.
  reader.u16be();
  const raw = new Writer();
  putNumber(reader, size, raw);
  putNumber(reader, size, raw);
  return raw.finish();
}

/** Adds the number of `half`, without the zeros that it does not need. */
function addInteger(half: Bytes, to: Writer): void {
  let start: i64 = 0;
  while (start < half.length - 1 && half.at(start) === 0) {
    start += 1;
  }
  const digits = half.slice(start);
  const isHigh = digits.at(0) >= HIGH_BIT;
  to.u8(INTEGER);
  to.u8(byteOf(isHigh ? digits.length + 1 : digits.length));
  if (isHigh) {
    to.u8(0);
  }
  to.bytes(digits);
}

/** The signature in DER of its two numbers, of the same size. */
export function derOfRaw(raw: Bytes): Bytes {
  const size = wholeOf(raw.length / 2);
  const numbers = new Writer();
  addInteger(raw.slice(0, size), numbers);
  addInteger(raw.slice(size), numbers);
  const contents = numbers.finish();
  const der = new Writer();
  der.u8(SEQUENCE);
  der.u8(byteOf(contents.length));
  der.bytes(contents);
  return der.finish();
}
