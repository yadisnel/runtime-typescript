// Compares rt:bytes with plain lists and with `DataView`, over random values and the limits.
import { Bytes, BytesMut, constantTimeEquals, Reader, Writer } from "rt:bytes";
import { i32, i64, u8, u32, u64 } from "rt:num";

let seed = 777;
function next(limit: number): number {
  seed = (Math.imul(seed, 1103515245) + 12345) & 0x7fffffff;
  return Math.floor((seed / 0x80000000) * limit);
}

const wrong: string[] = [];
let checks = 0;
function same(what: string, got: string, expected: string): void {
  checks += 1;
  if (got !== expected && wrong.length < 25) {
    wrong.push(`${what}: ${got}, expected ${expected}`);
  }
}

function outcome(make: () => string): string {
  try {
    return make();
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "other";
  }
}

const INDEX = "RangeError ERR_INDEX_RANGE";

function some(most: number, values: number): number[] {
  return Array.from({ length: next(most + 1) }, () => next(values));
}

function bytesOf(list: readonly number[]): Bytes {
  return Bytes.from(new Uint8Array(list));
}

function shown(bytes: Bytes): string {
  return bytes.toUint8Array().join();
}

function find(list: readonly number[], needle: readonly number[], from: number): number {
  const start = Math.min(Math.max(from < 0 ? from + list.length : from, 0), list.length);
  for (let i = start; i + needle.length <= list.length; i += 1) {
    if (needle.every((byte, j) => list[i + j] === byte)) {
      return i;
    }
  }
  return -1;
}

function parts(list: readonly number[], sep: readonly number[]): string {
  if (sep.length === 0) {
    return list.join("|");
  }
  const found: string[] = [];
  let start = 0;
  for (;;) {
    const at = find(list, sep, start);
    if (at < 0) {
      found.push(list.slice(start).join());
      return found.join("|");
    }
    found.push(list.slice(start, at).join());
    start = at + sep.length;
  }
}

function order(a: readonly number[], b: readonly number[]): number {
  for (let i = 0; i < Math.min(a.length, b.length); i += 1) {
    const [x, y] = [a[i] ?? 0, b[i] ?? 0];
    if (x !== y) {
      return x < y ? -1 : 1;
    }
  }
  return Math.sign(a.length - b.length);
}

function reads(): void {
  for (let round = 0; round < 4000; round += 1) {
    const values = [2, 3, 256][next(3)] ?? 2;
    const list = some([4, 12, 90][next(3)] ?? 4, values);
    const needle = next(2) === 0
      ? some(4, values)
      : list.slice(next(list.length + 1)).slice(0, 1 + next(40));
    const what = `${list} / ${needle}`;
    const [all, part] = [bytesOf(list), bytesOf(needle)];
    const from = next(2 * list.length + 5) - list.length - 2;
    same(
      `${what} indexOf ${from}`,
      `${all.indexOf(part, i64(from))} ${all.indexOf(part)}`,
      `${find(list, needle, from)} ${find(list, needle, 0)}`,
    );
    const byte = next(values);
    same(
      `${what} indexOf byte ${byte}`,
      `${all.indexOf(u8(byte), i64(from))}`,
      `${find(list, [byte], from)}`,
    );
    same(`${what} split`, all.split(part).map(shown).join("|"), parts(list, needle));
    same(`${what} split byte`, all.split(u8(byte)).map(shown).join("|"), parts(list, [byte]));
    const isStart = needle.length <= list.length && needle.every((one, i) => list[i] === one);
    const isEnd =
      needle.length <= list.length &&
      needle.every((one, i) => list[list.length - needle.length + i] === one);
    same(`${what} edges`, `${all.startsWith(part)} ${all.endsWith(part)}`, `${isStart} ${isEnd}`);
    const place = order(list, needle);
    same(
      `${what} compare`,
      `${all.compare(part)} ${all.equals(part)} ${constantTimeEquals(all, part)}`,
      `${place} ${place === 0} ${place === 0}`,
    );
    const to = next(2 * list.length + 5) - list.length - 2;
    same(
      `${what} slice ${from} ${to}`,
      shown(all.slice(i64(from), i64(to))),
      list.slice(from, to).join(),
    );
    same(
      `${what} at ${from}`,
      outcome(() => `${all.at(i64(from))}`),
      from < 0 ? INDEX : `${list[from] ?? INDEX}`,
    );
    same(`${what} hex`, all.toHex(), list.map((one) => one.toString(16).padStart(2, "0")).join(""));
    const base64 = btoa(String.fromCharCode(...list));
    same(
      `${what} base64`,
      `${all.toBase64()} ${all.toBase64(true)}`,
      `${base64} ${base64.replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "")}`,
    );
    same(
      `${what} text`,
      all.toText(),
      new TextDecoder("utf-8", { ignoreBOM: true }).decode(new Uint8Array(list)),
    );
    same(
      `${what} concat`,
      shown(Bytes.concat([all, Bytes.empty(), part, all])),
      [...list, ...needle, ...list].join(),
    );
  }
}

/** Every step on a buffer and on a list, with the values taken out of it, which never change. */
function buffers(): void {
  for (let round = 0; round < 300; round += 1) {
    const buffer = new BytesMut(i64(next(20)));
    let list: number[] = [];
    const taken: { bytes: Bytes; expected: string }[] = [];
    for (let step = 0; step < 60; step += 1) {
      const kind = next(9);
      const n = next(list.length + 3) - 1;
      if (kind <= 1) {
        const byte = next(256);
        buffer.push(u8(byte));
        list.push(byte);
      } else if (kind <= 3) {
        const more = some(30, 256);
        buffer.append(kind === 2 ? bytesOf(more) : new Uint8Array(more));
        list.push(...more);
      } else if (kind === 4) {
        const last = taken.at(-1);
        if (last !== undefined) {
          buffer.append(last.bytes);
          list.push(...last.bytes.toUint8Array());
        }
      } else if (kind === 5) {
        same("set", outcome(() => {
          buffer.set(i64(n), u8(7));
          return "set";
        }), n < 0 || n >= list.length ? INDEX : "set");
        list = list.map((one, i) => (i === n ? 7 : one));
      } else if (kind === 6) {
        same("truncate", outcome(() => {
          buffer.truncate(i64(n));
          return "cut";
        }), n < 0 ? INDEX : "cut");
        list = n < 0 ? list : list.slice(0, n);
      } else if (kind === 7) {
        const expected = n < 0 || n > list.length ? INDEX : list.slice(0, n).join();
        same("splitTo", outcome(() => {
          const bytes = buffer.splitTo(i64(n));
          taken.push({ bytes, expected });
          return shown(bytes);
        }), expected);
        list = expected === INDEX ? list : list.slice(n);
      } else if (next(4) === 0) {
        taken.push({ bytes: buffer.freeze(), expected: list.join() });
        list = [];
        same("freeze", `${buffer.length} ${buffer.capacity}`, "0 0");
      } else {
        buffer.reserve(i64(next(50)));
      }
      same("length", `${buffer.length} ${buffer.capacity >= buffer.length}`, `${list.length} true`);
    }
    taken.push({ bytes: buffer.freeze(), expected: list.join() });
    for (const { bytes, expected } of taken) {
      same("taken", shown(bytes), expected);
    }
  }
}

function records(): void {
  const view = new DataView(new ArrayBuffer(8));
  const writer = new Writer();
  for (let round = 0; round < 1500; round += 1) {
    for (let i = 0; i < 8; i += 1) {
      view.setUint8(i, [0, 255, 127, 128, next(256), next(256)][next(6)] ?? 0);
    }
    for (const isLittle of [true, false]) {
      const [a, b, c, d] = [
        view.getUint16(0, isLittle),
        view.getInt16(0, isLittle),
        view.getUint32(0, isLittle),
        view.getInt32(0, isLittle),
      ];
      const [e, f, g, h] = [
        view.getBigUint64(0, isLittle),
        view.getBigInt64(0, isLittle),
        view.getFloat32(0, isLittle),
        view.getFloat64(0, isLittle),
      ];
      const reader = new Reader(Bytes.from(new Uint8Array(view.buffer)));
      const again = (read: () => string): string => {
        reader.position = 0;
        return read();
      };
      const got = isLittle
        ? [
            again(() => `${reader.u16le()}`),
            again(() => `${reader.i16le()}`),
            again(() => `${reader.u32le()}`),
            again(() => `${reader.i32le()}`),
            again(() => `${reader.u64le()}`),
            again(() => `${reader.i64le()}`),
            again(() => `${reader.f32le()}`),
            again(() => `${reader.f64le()}`),
          ]
        : [
            again(() => `${reader.u16be()}`),
            again(() => `${reader.i16be()}`),
            again(() => `${reader.u32be()}`),
            again(() => `${reader.i32be()}`),
            again(() => `${reader.u64be()}`),
            again(() => `${reader.i64be()}`),
            again(() => `${reader.f32be()}`),
            again(() => `${reader.f64be()}`),
          ];
      same("read", got.join(" "), `${a} ${b} ${c} ${d} ${e} ${f} ${g} ${h}`);
      if (isLittle) {
        writer.u16le(u32(a));
        writer.i16le(i32(b));
        writer.u32le(u32(c));
        writer.i32le(i32(d));
        writer.u64le(u64(e));
        writer.i64le(i64(f));
      } else {
        writer.u16be(u32(a));
        writer.i16be(i32(b));
        writer.u32be(u32(c));
        writer.i32be(i32(d));
        writer.u64be(u64(e));
        writer.i64be(i64(f));
      }
      const own = new Uint8Array(view.buffer);
      const expected = [
        ...own.slice(0, 2),
        ...own.slice(0, 2),
        ...own.slice(0, 4),
        ...own.slice(0, 4),
        ...own,
        ...own,
      ];
      same("written", shown(writer.finish()), expected.join());
      const [whole, signed] = [u64(e), i64(f)];
      writer.varU64(whole);
      writer.varI64(signed);
      const numbers = new Reader(writer.finish());
      same(
        "variable",
        `${numbers.varU64()} ${numbers.varI64()} ${numbers.remaining}`,
        `${e} ${f} 0`,
      );
    }
  }
  const short = new Reader(bytesOf([1, 2, 3]));
  const end = "RangeError ERR_UNEXPECTED_END";
  for (const read of [
    () => short.u32le(),
    () => short.i32be(),
    () => short.u64le(),
    () => short.f64be(),
    () => short.bytes(4).length,
    () => short.text(4),
  ]) {
    same("past the end", `${outcome(() => `${read()}`)} ${short.position}`, `${end} 0`);
  }
  same("skip", outcome(() => {
    short.skip(4);
    return "";
  }), end);
  same("negative", outcome(() => `${short.bytes(-1).length}`), INDEX);
  same("position", outcome(() => {
    short.position = 4;
    return "";
  }), INDEX);
  const long = (list: number[]): string => {
    const reader = new Reader(bytesOf(list));
    return `${outcome(() => `${reader.varU64()}`)} ${reader.position}`;
  };
  const full = Array.from({ length: 9 }, () => 255);
  same("ten bytes", long([...full, 1]), `${2n ** 64n - 1n} 10`);
  same("too big", long([...full, 2]), "RangeError ERR_INT_RANGE 0");
  same("too long", long([...full, 129, 0]), "RangeError ERR_INT_RANGE 0");
  same("cut", long([128, 128]), `${end} 0`);
}

export function run(): string {
  reads();
  buffers();
  records();
  return [`${checks > 70000}`, ...wrong].join("\n");
}
