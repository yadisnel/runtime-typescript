// @environment: each type of a number is written with all its digits, wherever the value is.
import { stringify, stringify$2 } from "./rt:lang/json.ts";

interface Sizes {
  word: u32;
  long: u64;
  signed: i32;
  far: i64;
  byte: u8;
  single: f32;
}

export function run(): string {
  const words: u32[] = [4294967295, 1];
  const longs: u64[] = [9223372036854775808, 2];
  const ints: i32[] = [-1, 1];
  const fars: i64[] = [-9223372036854775807, 2];
  const pair: [u32, i32] = [4294967295, -1];
  const optional: (u32 | undefined)[] = [4294967295, undefined];
  const mixed: (u32 | string)[] = [4000000000, "text"];
  const sizes: Sizes = {
    word: 4294967295,
    long: 9223372036854775808,
    signed: -1,
    far: -9223372036854775807,
    byte: 255,
    single: 0.5,
  };
  const hidden: unknown = sizes;
  const hiddenWords: unknown = words;
  return [
    stringify(hidden) ?? "",
    stringify(hiddenWords) ?? "",
    stringify$2(hidden, ["word", "signed", "byte"]) ?? "",
    stringify$2(sizes, (_key, value) => value) ?? "",
    stringify([words, ints]) ?? "",
    stringify({ words, longs, ints, fars, pair, optional, mixed }) ?? "",
  ].join("\n");
}
