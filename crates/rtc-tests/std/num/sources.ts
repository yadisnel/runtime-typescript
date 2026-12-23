// The values of `i64` and `u64` as sources, and the conversions to floats (022 FR-001).

import { f32, f64, i32, i64, u32, u64, u8 } from "rt:num";

function told(run: () => string): string {
  try {
    return run();
  } catch (error) {
    return error instanceof RangeError ? `${error.code} ${error.message}` : "another error";
  }
}
export function run(): string {
  const out: string[] = [];
  const long: i64 = -5;
  const large: u64 = u64.MAX;

  out.push(`${i32(long)} ${i64(long)} ${i32.wrapping(large)} ${i64.wrapping(large)}`);
  out.push(`${u8.wrapping(long)} ${u32.wrapping(long)} ${u64.wrapping(long)}`);
  out.push(`${u8.saturating(long)} ${u64.saturating(long)} ${i32.saturating(large)} ${i64.saturating(large)}`);
  out.push(told(() => `${u64(long)}`));
  out.push(told(() => `${i64(large)}`));
  out.push(told(() => `${u8(i64.MAX)}`));
  out.push(`${u64(i64.MAX)} ${i64(u64(7))} ${u64(large)}`);

  out.push(`${f32(0.1)} ${f32(1e300)} ${f32(-1e300)} ${f32(Number.NaN)} ${f32(1e-50)}`);
  out.push(`${f32("0.1")} ${f32("  7 ")} ${f32("seven")} ${f32(16777217n)} ${f32(i64.MAX)}`);
  out.push(`${f64("0x10")} ${f64("")} ${f64("1e400")} ${f64(9007199254740993n)} ${f64(large)} ${f64(long)}`);
  out.push(`${Object.is(f64("-0"), -0)} ${Object.is(f32(-0), -0)}`);
  return out.join("\n");
}
