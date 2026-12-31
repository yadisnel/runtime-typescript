// The value given in place of a native number that is not there: a literal is one of its type.

import { checkedAdd, f32, i32, i64, u8 } from "rt:num";
import { None, type Option, Some } from "rt:result";

const least: i32 = -3;
const long: i64 = 9_007_199_254_740_993;

function first(values: i64[]): Option<i64> {
  return values.length > 0 ? new Some(values[0]!) : new None();
}

const half: Option<f32> = new Some(f32(0.5));
const whole: i32 = i32.tryParse("no").unwrapOr(0);
const added: i32 = i32.tryParse("41").unwrapOr(0) + 1;

export function run(): string {
  return [
    `${whole} ${added}`,
    `${i32.tryParse("x").unwrapOr(least)} ${i64.tryParse("x").unwrapOr(long)}`,
    `${i64.tryParse("9007199254740993").unwrapOr(0) + 1}`,
    `${u8.tryParse("256").unwrapOr(255)}`,
    `${first([]).unwrapOr(-1)} ${first([long]).unwrapOr(-1)}`,
    `${half.unwrapOr(1.5)}`,
    `${checkedAdd<i32>(i32.MAX, 1)}`,
  ].join("\n");
}
