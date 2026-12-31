// The operations of `rt:num` given as values, and named through the whole module.

import * as num from "rt:num";
import { checkedAdd, idiv, wrappingAdd } from "rt:num";

function folded(values: readonly u8[], join: (a: u8, b: u8) => u8): u8 {
  let total: u8 = 0;
  for (const value of values) {
    total = join(total, value);
  }
  return total;
}

function limit(): i64 {
  return num.i64.MAX;
}

export function run(): string {
  const next: (a: i64, b: i64) => i64 | null = checkedAdd;
  const half: (a: i32, b: i32) => i32 = idiv;
  const bytes: u8[] = [200, 100];
  return [
    folded(bytes, wrappingAdd),
    folded(bytes, num.saturatingAdd),
    next(limit(), 1),
    next(limit(), -1),
    half(7, 2),
    num.popcount(limit()),
    num.decimal.from("0.10").add(num.decimal.ONE),
    num.i32.tryParse("12").unwrap(),
    num.i32.tryParse("x").isErr(),
  ].join(" ");
}
