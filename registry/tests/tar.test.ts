import { Bytes } from "rt:bytes";
import type { i64 } from "rt:num";
import { expect, test } from "rt:test";

import { filesOf, tarOf } from "../src/lib/tar.ts";

const BLOCK = 512;

function shown(files: ReadonlyMap<string, Bytes>): [string, string][] {
  return [...files].map(([path, bytes]) => [path, bytes.toText()]);
}

test("the files of a tar are those that went in", () => {
  const files: [string, string][] = [
    ["empty", ""],
    ["out/a.txt", "a".repeat(BLOCK)],
    ["ñ", "b".repeat(BLOCK + 1)],
  ];
  const tar = tarOf(new Map(files.map(([path, text]) => [path, Bytes.from(text)])));
  expect(Number(tar.length) % BLOCK).toBe(0);
  expect(shown(filesOf(tar))).toEqual(files);
  expect(tarOf(new Map()).toHex()).toBe("00".repeat(2 * BLOCK));
});

test("a header has the fields of POSIX in their places", () => {
  const header = tarOf(new Map([["a", Bytes.from("12345678")]]));
  const text = (at: i64, end: i64): string => header.slice(at, end).toText();
  expect(text(100, 108)).toBe("0000644\0");
  expect(text(124, 136)).toBe("00000000010\0");
  expect(text(156, 157)).toBe("0");
  expect(text(257, 265)).toBe("ustar\0" + "00");
  // Seven digits at most, a zero and a space, as the checksum has always been.
  expect(/^0[0-7]{5}\0 $/.test(text(148, 156))).toBe(true);
});

test("a tar that is wrong is refused", () => {
  const tar = tarOf(new Map([["a", Bytes.from("text")]])).toUint8Array();
  const changed = new Uint8Array(tar);
  changed.set([66], 0);
  expect(() => filesOf(Bytes.from(changed))).toThrow("wrong");
  expect(() => filesOf(Bytes.from(tar.slice(0, BLOCK)))).toThrow("wrong");
  expect(() => tarOf(new Map([["a".repeat(101), Bytes.empty()]]))).toThrow("too long");
});
