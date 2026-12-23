// The program of `fuzz/targets/reader.rs`: reads a frame with the methods that the input names and tells what each one
// gave and where it left the reader.
import { Bytes, Reader } from "rt:bytes";
import { i64 } from "rt:num";

/** The bytes that the hexadecimal digits of `text` say. */
function decoded(text: string): Uint8Array {
  const out = new Uint8Array(text.length / 2);
  for (let at = 0; at < out.length; at += 1) {
    out[at] = Number.parseInt(text.slice(at * 2, at * 2 + 2), 16);
  }
  return out;
}

/** What the method number `method` gives; `count` is the argument of those that take one. */
function read(reader: Reader, method: number, count: i64): string {
  switch (method) {
    case 0:
      return `${reader.u8()}`;
    case 1:
      return `${reader.i8()}`;
    case 2:
      return `${reader.u16le()}`;
    case 3:
      return `${reader.u16be()}`;
    case 4:
      return `${reader.i16le()}`;
    case 5:
      return `${reader.i16be()}`;
    case 6:
      return `${reader.u32le()}`;
    case 7:
      return `${reader.u32be()}`;
    case 8:
      return `${reader.i32le()}`;
    case 9:
      return `${reader.i32be()}`;
    case 10:
      return `${reader.u64le()}`;
    case 11:
      return `${reader.u64be()}`;
    case 12:
      return `${reader.i64le()}`;
    case 13:
      return `${reader.i64be()}`;
    case 14:
      return `${reader.f32le()}`;
    case 15:
      return `${reader.f32be()}`;
    case 16:
      return `${reader.f64le()}`;
    case 17:
      return `${reader.f64be()}`;
    case 18:
      return `${reader.varU64()}`;
    case 19:
      return `${reader.varI64()}`;
    case 20:
      return reader.bytes(count).toHex();
    case 21:
      return reader.text(count);
    case 22:
      reader.skip(count);
      return "";
    default:
      reader.position = count;
      return "";
  }
}

export function run(methods: string, frame: string): string {
  const calls = new DataView(decoded(methods).buffer);
  // The frame is a part of the bytes, so that a place counted from the wrong start shows.
  const reader = new Reader(Bytes.view(decoded(`ffff${frame}ffff`)).slice(2, -2));
  const out: string[] = [];
  for (let at = 0; at < calls.byteLength; at += 2) {
    let result = "";
    try {
      result = read(reader, calls.getUint8(at), i64(calls.getInt8(at + 1)));
    } catch (error) {
      result = error instanceof RangeError ? `${error.code}` : "another error";
    }
    out.push(`${result} @${reader.position}+${reader.remaining}`);
  }
  return out.join("\n");
}
