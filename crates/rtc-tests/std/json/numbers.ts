// Each numeric type, read with no rounding (026 FR-004).
import { json } from "rt:json";
import type { decimal } from "rt:num";

const lines: string[] = [];

function print(...values: unknown[]): void {
  lines.push(values.map((value) => String(value)).join(" "));
}

function range<T>(read: (text: string) => T, texts: string[]): void {
  const found = texts.map((text) => {
    try {
      return `${read(text)}`;
    } catch {
      return "no";
    }
  });
  print(found.join(" "));
}

range((text) => json.parse<u8>(text), ["0", "255", "256", "-1"]);
range((text) => json.parse<i32>(text), ["-2147483648", "2147483647", "2147483648"]);
range((text) => json.parse<u32>(text), ["4294967295", "4294967296"]);
range((text) => json.parse<i64>(text), [
  "9223372036854775807",
  "-9223372036854775808",
  "9223372036854775808",
  "9007199254740993",
]);
range((text) => json.parse<u64>(text), ["18446744073709551615", "18446744073709551616"]);
// An integer may be written with an exponent or with zeros after the point.
range((text) => json.parse<i32>(text), ["1.0", "1e3", "12.50e1", "1.5", "1e-1", "10e-1"]);
range((text) => json.parse<f64>(text), ["0.1", "1e308", "1e309", "5e-324", "-0.5"]);
range((text) => json.parse<f32>(text), ["0.5", "16777216", '"1"']);
range((text) => json.parse<decimal>(text), ['"12.50"', "12.50", '"0.1"', '"x"', "true"]);

export function run(): string {
  return lines.join("\n");
}
