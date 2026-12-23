// `parse` and `tryParse` of each type of integer (022 FR-002).

import { type IntType, type NumError, i32, i64, u32, u64, u8 } from "rt:num";
import type { Result } from "rt:result";

/** What `run` gives, or its error. */
function told(run: () => string): string {
  try {
    return run();
  } catch (error) {
    return error instanceof RangeError || error instanceof SyntaxError
      ? `${error.name} ${error.code} ${error.message}`
      : "another error";
  }
}

function shown<T extends IntType>(result: Result<T, NumError>): string {
  return result.isOk() ? `${result.value}` : `failed ${result.error.code}`;
}

function i32Values(): string[] {
  return [
    `${i32.parse("-2147483648")}`,
    `${i32.parse("2147483647")}`,
    told(() => `${i32.parse("-2147483649")}`),
    told(() => `${i32.parse("2147483648")}`),
    `${i32.parse("+5")}`,
    `${i32.parse("-5")}`,
    `${i32.parse("-0")}`,
    told(() => `${i32.parse("")}`),
    told(() => `${i32.parse("+")}`),
    told(() => `${i32.parse(" 1")}`),
    told(() => `${i32.parse("1 ")}`),
    told(() => `${i32.parse("1.0")}`),
    told(() => `${i32.parse("1_0")}`),
    told(() => `${i32.parse("9", 8)}`),
    `${i32.parse("7f", 16)}`,
    `${i32.parse("7F", 16)}`,
    `${i32.parse("zik0zj", 36)}`,
    `${i32.parse("1111111111111111111111111111111", 2)}`,
    told(() => `${i32.parse("10000000000000000000000000000000", 2)}`),
    `${i32.parse("-80000000", 16)}`,
    told(() => `${i32.parse("1", 1)}`),
    told(() => `${i32.parse("1", 37)}`),
    told(() => `${i32.parse("zzzzzzzzzzzzzzzzzzzzzzzzzzzzzz", 36)}`),
    told(() => `${i32.parse("é", 36)}`),
    told(() => `${i32.parse("@", 36)}`),
    told(() => `${i32.parse("{", 36)}`),
    `${shown(i32.tryParse("-2147483648"))}`,
    `${shown(i32.tryParse("2147483647"))}`,
    `${shown(i32.tryParse("-2147483649"))}`,
    `${shown(i32.tryParse("2147483648"))}`,
    `${shown(i32.tryParse("+5"))}`,
    `${shown(i32.tryParse("-5"))}`,
    `${shown(i32.tryParse("-0"))}`,
    `${shown(i32.tryParse(""))}`,
    `${shown(i32.tryParse("+"))}`,
    `${shown(i32.tryParse("zz", 36))}`,
    told(() => `${shown(i32.tryParse("1", 37))}`),
  ];
}

function i64Values(): string[] {
  return [
    `${i64.parse("-9223372036854775808")}`,
    `${i64.parse("9223372036854775807")}`,
    told(() => `${i64.parse("-9223372036854775809")}`),
    told(() => `${i64.parse("9223372036854775808")}`),
    `${i64.parse("+5")}`,
    `${i64.parse("-5")}`,
    `${i64.parse("-0")}`,
    told(() => `${i64.parse("")}`),
    told(() => `${i64.parse("+")}`),
    told(() => `${i64.parse(" 1")}`),
    told(() => `${i64.parse("1 ")}`),
    told(() => `${i64.parse("1.0")}`),
    told(() => `${i64.parse("1_0")}`),
    told(() => `${i64.parse("9", 8)}`),
    `${i64.parse("7f", 16)}`,
    `${i64.parse("7F", 16)}`,
    `${i64.parse("1y2p0ij32e8e7", 36)}`,
    `${i64.parse("111111111111111111111111111111111111111111111111111111111111111", 2)}`,
    told(() => `${i64.parse("1000000000000000000000000000000000000000000000000000000000000000", 2)}`),
    `${i64.parse("-8000000000000000", 16)}`,
    told(() => `${i64.parse("1", 1)}`),
    told(() => `${i64.parse("1", 37)}`),
    told(() => `${i64.parse("zzzzzzzzzzzzzzzzzzzzzzzzzzzzzz", 36)}`),
    told(() => `${i64.parse("é", 36)}`),
    told(() => `${i64.parse("@", 36)}`),
    told(() => `${i64.parse("{", 36)}`),
    `${shown(i64.tryParse("-9223372036854775808"))}`,
    `${shown(i64.tryParse("9223372036854775807"))}`,
    `${shown(i64.tryParse("-9223372036854775809"))}`,
    `${shown(i64.tryParse("9223372036854775808"))}`,
    `${shown(i64.tryParse("+5"))}`,
    `${shown(i64.tryParse("-5"))}`,
    `${shown(i64.tryParse("-0"))}`,
    `${shown(i64.tryParse(""))}`,
    `${shown(i64.tryParse("+"))}`,
    `${shown(i64.tryParse("zz", 36))}`,
    told(() => `${shown(i64.tryParse("1", 37))}`),
  ];
}

function u8Values(): string[] {
  return [
    `${u8.parse("0")}`,
    `${u8.parse("255")}`,
    told(() => `${u8.parse("-1")}`),
    told(() => `${u8.parse("256")}`),
    `${u8.parse("+5")}`,
    told(() => `${u8.parse("-5")}`),
    `${u8.parse("-0")}`,
    told(() => `${u8.parse("")}`),
    told(() => `${u8.parse("+")}`),
    told(() => `${u8.parse(" 1")}`),
    told(() => `${u8.parse("1 ")}`),
    told(() => `${u8.parse("1.0")}`),
    told(() => `${u8.parse("1_0")}`),
    told(() => `${u8.parse("9", 8)}`),
    `${u8.parse("7f", 16)}`,
    `${u8.parse("7F", 16)}`,
    `${u8.parse("73", 36)}`,
    `${u8.parse("11111111", 2)}`,
    told(() => `${u8.parse("100000000", 2)}`),
    `${u8.parse("0", 16)}`,
    told(() => `${u8.parse("1", 1)}`),
    told(() => `${u8.parse("1", 37)}`),
    told(() => `${u8.parse("zzzzzzzzzzzzzzzzzzzzzzzzzzzzzz", 36)}`),
    told(() => `${u8.parse("é", 36)}`),
    told(() => `${u8.parse("@", 36)}`),
    told(() => `${u8.parse("{", 36)}`),
    `${shown(u8.tryParse("0"))}`,
    `${shown(u8.tryParse("255"))}`,
    `${shown(u8.tryParse("-1"))}`,
    `${shown(u8.tryParse("256"))}`,
    `${shown(u8.tryParse("+5"))}`,
    `${shown(u8.tryParse("-5"))}`,
    `${shown(u8.tryParse("-0"))}`,
    `${shown(u8.tryParse(""))}`,
    `${shown(u8.tryParse("+"))}`,
    `${shown(u8.tryParse("zz", 36))}`,
    told(() => `${shown(u8.tryParse("1", 37))}`),
  ];
}

function u32Values(): string[] {
  return [
    `${u32.parse("0")}`,
    `${u32.parse("4294967295")}`,
    told(() => `${u32.parse("-1")}`),
    told(() => `${u32.parse("4294967296")}`),
    `${u32.parse("+5")}`,
    told(() => `${u32.parse("-5")}`),
    `${u32.parse("-0")}`,
    told(() => `${u32.parse("")}`),
    told(() => `${u32.parse("+")}`),
    told(() => `${u32.parse(" 1")}`),
    told(() => `${u32.parse("1 ")}`),
    told(() => `${u32.parse("1.0")}`),
    told(() => `${u32.parse("1_0")}`),
    told(() => `${u32.parse("9", 8)}`),
    `${u32.parse("7f", 16)}`,
    `${u32.parse("7F", 16)}`,
    `${u32.parse("1z141z3", 36)}`,
    `${u32.parse("11111111111111111111111111111111", 2)}`,
    told(() => `${u32.parse("100000000000000000000000000000000", 2)}`),
    `${u32.parse("0", 16)}`,
    told(() => `${u32.parse("1", 1)}`),
    told(() => `${u32.parse("1", 37)}`),
    told(() => `${u32.parse("zzzzzzzzzzzzzzzzzzzzzzzzzzzzzz", 36)}`),
    told(() => `${u32.parse("é", 36)}`),
    told(() => `${u32.parse("@", 36)}`),
    told(() => `${u32.parse("{", 36)}`),
    `${shown(u32.tryParse("0"))}`,
    `${shown(u32.tryParse("4294967295"))}`,
    `${shown(u32.tryParse("-1"))}`,
    `${shown(u32.tryParse("4294967296"))}`,
    `${shown(u32.tryParse("+5"))}`,
    `${shown(u32.tryParse("-5"))}`,
    `${shown(u32.tryParse("-0"))}`,
    `${shown(u32.tryParse(""))}`,
    `${shown(u32.tryParse("+"))}`,
    `${shown(u32.tryParse("zz", 36))}`,
    told(() => `${shown(u32.tryParse("1", 37))}`),
  ];
}

function u64Values(): string[] {
  return [
    `${u64.parse("0")}`,
    `${u64.parse("18446744073709551615")}`,
    told(() => `${u64.parse("-1")}`),
    told(() => `${u64.parse("18446744073709551616")}`),
    `${u64.parse("+5")}`,
    told(() => `${u64.parse("-5")}`),
    `${u64.parse("-0")}`,
    told(() => `${u64.parse("")}`),
    told(() => `${u64.parse("+")}`),
    told(() => `${u64.parse(" 1")}`),
    told(() => `${u64.parse("1 ")}`),
    told(() => `${u64.parse("1.0")}`),
    told(() => `${u64.parse("1_0")}`),
    told(() => `${u64.parse("9", 8)}`),
    `${u64.parse("7f", 16)}`,
    `${u64.parse("7F", 16)}`,
    `${u64.parse("3w5e11264sgsf", 36)}`,
    `${u64.parse("1111111111111111111111111111111111111111111111111111111111111111", 2)}`,
    told(() => `${u64.parse("10000000000000000000000000000000000000000000000000000000000000000", 2)}`),
    `${u64.parse("0", 16)}`,
    told(() => `${u64.parse("1", 1)}`),
    told(() => `${u64.parse("1", 37)}`),
    told(() => `${u64.parse("zzzzzzzzzzzzzzzzzzzzzzzzzzzzzz", 36)}`),
    told(() => `${u64.parse("é", 36)}`),
    told(() => `${u64.parse("@", 36)}`),
    told(() => `${u64.parse("{", 36)}`),
    `${shown(u64.tryParse("0"))}`,
    `${shown(u64.tryParse("18446744073709551615"))}`,
    `${shown(u64.tryParse("-1"))}`,
    `${shown(u64.tryParse("18446744073709551616"))}`,
    `${shown(u64.tryParse("+5"))}`,
    `${shown(u64.tryParse("-5"))}`,
    `${shown(u64.tryParse("-0"))}`,
    `${shown(u64.tryParse(""))}`,
    `${shown(u64.tryParse("+"))}`,
    `${shown(u64.tryParse("zz", 36))}`,
    told(() => `${shown(u64.tryParse("1", 37))}`),
  ];
}

export function run(): string {
  const parts = [i32Values(), i64Values(), u8Values(), u32Values(), u64Values()];
  return parts.map((part) => part.join("\n")).join("\n");
}
