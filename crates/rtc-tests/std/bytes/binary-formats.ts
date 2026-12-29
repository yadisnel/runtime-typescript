// `Reader` and `Writer` (024 T001): each width in both orders, LEB128, and what does not fit.
import { Bytes, Reader, Writer } from "rt:bytes";
import { f32, f64, i32, i64, u8, u32, u64 } from "rt:num";

const lines: string[] = [];

function show<T>(name: string, value: T): void {
  lines.push(`${name}: ${String(value)}`);
}

function thrown(action: () => void): string {
  try {
    action();
    return "nothing";
  } catch (error) {
    return error instanceof RangeError ? `${error.name} ${error.code}` : "other";
  }
}

function integers(): void {
  const writer = new Writer();
  writer.u8(u8(200));
  writer.i8(i32(-2));
  writer.u16le(u32(0x1234));
  writer.u16be(u32(0x1234));
  writer.i16le(i32(-2));
  writer.i16be(i32(-300));
  writer.u32le(u32(0x89abcdef));
  writer.u32be(u32(0x89abcdef));
  writer.i32le(i32(-2));
  writer.i32be(i32(-70000));
  writer.u64le(u64(0x89abcdef01234567n));
  writer.u64be(u64(0x89abcdef01234567n));
  writer.i64le(i64(-2));
  writer.i64be(i64(-5000000000n));
  show("length", writer.length);
  const bytes = writer.finish();
  show("integers", bytes.toHex());
  const reader = new Reader(bytes);
  show("8 bits", `${reader.u8()} ${reader.i8()}`);
  show("16 bits", `${reader.u16le()} ${reader.u16be()} ${reader.i16le()} ${reader.i16be()}`);
  show("32 bits", `${reader.u32le()} ${reader.u32be()} ${reader.i32le()} ${reader.i32be()}`);
  show("unsigned", `${reader.u64le()} ${reader.u64be()}`);
  show("signed", `${reader.i64le()} ${reader.i64be()}`);
  show("remaining", reader.remaining);
}

function floats(): void {
  const writer = new Writer(2);
  writer.f32le(f32(1.5));
  writer.f32be(f32(-0.1));
  writer.f64le(f64(Math.PI));
  writer.f64be(f64(-1e300));
  writer.f64be(f64(Number.NaN));
  const bytes = writer.finish();
  show("floats", bytes.toHex());
  const reader = new Reader(bytes);
  show("f32", `${reader.f32le()} ${reader.f32be() === f32(-0.1)}`);
  show("f64", `${reader.f64le()} ${reader.f64be()} ${reader.f64be()}`);
}

function variable(): void {
  const unsigned = [0n, 127n, 128n, 300n, 0xffffffffn, 0x7fffffffffffffffn, 0xffffffffffffffffn];
  const signed = [0n, -1n, 1n, -64n, 64n, 9223372036854775807n, -9223372036854775808n];
  for (const value of unsigned) {
    const writer = new Writer();
    writer.varU64(u64(value));
    const bytes = writer.finish();
    show(`varU64 ${value}`, `${bytes.toHex()} ${new Reader(bytes).varU64()}`);
  }
  for (const value of signed) {
    const writer = new Writer();
    writer.varI64(i64(value));
    const bytes = writer.finish();
    show(`varI64 ${value}`, `${bytes.toHex()} ${new Reader(bytes).varI64()}`);
  }
}

function longVariable(): void {
  const cut = new Reader(Bytes.from([u8(1), u8(128), u8(128)]));
  cut.skip(1);
  show("varU64 cut", `${thrown(() => cut.varU64())} ${cut.position}`);
  const high = new Uint8Array(10).fill(255);
  high[9] = 2;
  const large = new Reader(Bytes.from(high));
  show("varU64 large", `${thrown(() => large.varU64())} ${large.position}`);
  const long = new Reader(Bytes.from(new Uint8Array(11).fill(128)));
  show("varU64 long", `${thrown(() => long.varU64())} ${long.position}`);
  const padded = new Reader(Bytes.from([u8(129), u8(0)]));
  show("varU64 padded", `${padded.varU64()} ${padded.position}`);
}

function texts(): void {
  const writer = new Writer();
  show("text length", `${writer.text("añ€")} ${writer.text("")} ${writer.text("\ud800")}`);
  writer.bytes(Bytes.from("xyz").slice(1));
  writer.bytes(new Uint8Array([1, 2, 3]).subarray(2));
  const bytes = writer.finish();
  show("texts", bytes.toHex());
  show("after finish", `${writer.length} ${writer.finish().length}`);
  writer.u8(u8(7));
  show("again", `${writer.finish().toHex()} ${bytes.length}`);
  const reader = new Reader(bytes);
  show("text", `${reader.text(6)} ${reader.position}`);
  show("wrong text", reader.text(1));
  reader.skip(2);
  const part = reader.bytes(2);
  show("bytes", `${part.toText()} ${reader.remaining}`);
}

function limits(): void {
  const reader = new Reader(Bytes.from("0123456").slice(2, 5));
  show("start", `${reader.position} ${reader.remaining}`);
  show("u32 past", `${thrown(() => reader.u32be())} ${reader.position}`);
  show("u64 past", `${thrown(() => reader.f64le())} ${reader.position}`);
  reader.position = i64(3);
  show("u8 past", `${thrown(() => reader.u8())} ${reader.position}`);
  show("bytes past", thrown(() => reader.bytes(1)));
  show("text past", thrown(() => reader.text(1)));
  show("skip past", thrown(() => reader.skip(1)));
  show("skip below", thrown(() => reader.skip(-1)));
  show("bytes below", thrown(() => reader.bytes(-1)));
  show("position past", thrown(() => { reader.position = i64(4); }));
  show("position below", thrown(() => { reader.position = i64(-1); }));
  reader.position = i64(0);
  show("back", reader.text(3));
}

function ranges(): void {
  const writer = new Writer();
  show("i8", `${thrown(() => writer.i8(i32(128)))} ${thrown(() => writer.i8(i32(-129)))}`);
  show("u16", `${thrown(() => writer.u16le(u32(65536)))} ${thrown(() => writer.u16be(u32(65535)))}`);
  show("i16", `${thrown(() => writer.i16le(i32(32768)))} ${thrown(() => writer.i16be(i32(-32769)))}`);
  show("written", writer.finish().toHex());
  show("capacity", thrown(() => new Writer(-1)));
}

export function run(): string {
  integers();
  floats();
  variable();
  longVariable();
  texts();
  limits();
  ranges();
  return lines.join("\n");
}
