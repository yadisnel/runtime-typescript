// An `f32` is the one nearest to the integer, which is not rounded to a double first.

import { f32, i64, u64 } from "rt:num";

export function run(): string {
  const half = 16777217n << 40n;
  return [
    f32(half),
    f32(half + 1n),
    f32(-half - 1n),
    f32((16777219n << 40n) - 1n),
    f32(16777217n),
    f32(10n ** 60n),
    f32(i64((16777217n << 38n) + 1n)),
    f32(u64((16777217n << 39n) + 1n)),
  ].join(" ");
}
