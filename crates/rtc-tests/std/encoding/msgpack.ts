// MessagePack (027 FR-004): the forms of its specification 2.0, and what is read from them.

import { Bytes } from "rt:bytes";
import { hex, msgpack } from "rt:encoding";
import { i64 as toI64, u64 as toU64 } from "rt:num";
import { ValidationError } from "rt:validate";

interface Order {
  id: u64;
  name: string;
  note?: string;
  lines: { price: number; count: i32 }[];
  at: Date;
  data: Bytes;
  size: [i32, f32];
  parent: Order | null;
}

interface Any {
  value: unknown;
}

class Point {
  x = 1;
  #hidden = 2;
  get y(): number {
    return this.#hidden;
  }
}

function packed<T>(value: T): string {
  return msgpack.encode<T>(value).toHex();
}

function refused(run: () => unknown): void {
  try {
    run();
    console.log("accepted");
  } catch (error) {
    if (error instanceof ValidationError) {
      console.log(error.issues.map(({ path, code }) => `${path} ${code}`).join(", "));
    } else if (error instanceof SyntaxError || error instanceof TypeError) {
      console.log(`${error.name} ${error.code}: ${error.message}`);
    } else {
      console.log("another error");
    }
  }
}

// Integers.
for (const value of [0, 1, 127, 128, 255, 256, 65535, 65536, 4294967295, 4294967296, 9007199254740991]) {
  console.log(packed(value), packed(-value - 1));
}
for (const value of [-0, 0.5, -1.5, 9007199254740992, Infinity, NaN]) {
  console.log(packed(value));
}
const widest = toU64("18446744073709551615");
const least = toI64("-9223372036854775808");
const single: f32 = 0.5;
console.log(packed(widest), packed(least), packed(single), packed(18446744073709551615n), packed(-33n));

// The other values.
console.log(packed(null), packed(true), packed(false), packed(""), packed("a"), packed("Кириллица"));
console.log(packed([]), packed([1, undefined, null]), packed({}), packed({ a: 1, b: undefined, c: "x" }), packed(new Point()));
console.log(packed(new Uint8Array([1])), packed(hex.decode("ff00")));
for (const length of [31, 32, 255, 256, 65535, 65536]) {
  const text = "a".repeat(length);
  const list = Array.from({ length }, () => 0);
  console.log(packed(text).slice(0, 12), packed(Bytes.from(text)).slice(0, 12), packed(list).slice(0, 12));
}
for (const time of [0, 1514862245000, 1514862245678, 4294967296000, 17179869184000, -1000, -1]) {
  const form = msgpack.encode(new Date(time));
  console.log(form.toHex(), msgpack.decode<Date>(form).getTime() === time);
}
const unknowns: unknown[] = [1, "a", null, [true], { a: [2.5] }, new Date(0), new Uint8Array(1)];
console.log(packed(unknowns), packed<Any>({ value: JSON.parse("{\"a\":{\"b\":[1,-1]}}") }));

// Values that are read.
const child: Order = {
  id: widest,
  name: "child",
  lines: [{ price: 2.5, count: -3 }, { price: 7, count: 2 }],
  at: new Date(1514862245678),
  data: hex.decode("0102"),
  size: [1, 0.25],
  parent: null,
};
const back = msgpack.decode<Order>(msgpack.encode<Order>({ ...child, id: 5, name: "top", note: "n", parent: child }));
console.log(`${back.id} ${back.name} ${back.note} ${back.lines.length} ${back.at.toISOString()} ${back.data.toHex()}`);
const { parent } = back;
if (parent !== null) {
  console.log(`${parent.id} ${parent.name} ${parent.note} ${parent.lines[0]?.count} ${parent.size[1]} ${parent.parent}`);
}

function read<T>(text: string): T {
  return msgpack.decode<T>(hex.decode(text));
}

/** The value of any type that some bytes are, after those of an object with its key. */
function readAny(text: string): unknown {
  return read<Any>(`81a576616c7565${text}`).value;
}

// Forms that are longer than they need, and the numbers of an `unknown`.
console.log(`${read<i64>("d3ffffffffffffffff")} ${read<number>("cd0001")} ${read<string>("db0000000161")}`);
console.log(typeof readAny("cf0020000000000000"), typeof readAny("cf001fffffffffffff"));
console.log(`${read<i64>("d38000000000000000")} ${read<number>("ca3f000000")} ${read<Date>("d7ffa1dcd7c85a4af6a5").getTime()}`);

// What is refused.
for (const text of ["", "c1", "cc", "a261", "0000", "92", "8101c0", "81a161", "d40100", "d6fe00000000", "a1ff", "ddffffffff"]) {
  refused(() => readAny(text));
}
refused(() => readAny(`${"91".repeat(63)}c0`));
refused(() => readAny(`${"91".repeat(64)}c0`));
refused(() => readAny("d7ffffffffff00000000"));
refused(() => `${read<i64>("cf8000000000000000")}`);
refused(() => `${read<u64>("ff")}`);
refused(() => read<{ a: string; at: Date; data: Bytes }>("83a16101a26174a16ba464617461c0"));
refused(() => packed(18446744073709551616n));
refused(() => packed(new Date(NaN)));
refused(() => packed({ run: () => 1 }));

export function run(): string {
  return "";
}
