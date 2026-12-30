// `decimal` of `rt:num`, whose arithmetic the stand-in of `shims/num/` has in Node.
import { decimal, type RoundingMode } from "rt:num";

const MODES: readonly RoundingMode[] = ["half-even", "half-up", "half-down", "up", "down", "ceil", "floor"];
const VALUES = ["0", "-0.00", "1", "-1.5", "2.675", "1e3", "0.0001", "123456789.123456789", "-9999999999999999999999999999"];

function attempt(run: () => decimal): string {
  try {
    return run().toString();
  } catch (error) {
    return error instanceof RangeError || error instanceof SyntaxError ? `${error.name} ${error.code}` : "another error";
  }
}

export function run(): string {
  const lines: string[] = [];
  const values = VALUES.map((text) => decimal.from(text));
  for (const a of values) {
    for (const b of values) {
      const found = [() => a.add(b), () => a.sub(b), () => a.mul(b), () => a.div(b), () => a.rem(b), () => a.div(b, 4, "up")];
      lines.push(`${a} ${b}: ${found.map(attempt).join(" ")} ${a.compare(b)} ${a.equals(b)}`);
    }
  }
  for (const mode of MODES) {
    const shown = values.map((value) => attempt(() => value.round(0, mode)));
    lines.push(`${mode}: ${shown.join(" ")} ${attempt(() => decimal.fromNumber(2.675, 2, mode))}`);
  }
  for (const text of ["", ".", "1.", ".5", "+7", "1e", "1e-28", "1e-29", "1e28", "1,5", "0x10", " 1", "100e-30"]) {
    lines.push(`[${text}] ${attempt(() => decimal.parse(text))}`);
  }
  lines.push(attempt(() => decimal.fromNumber(NaN, 2)), attempt(() => decimal.from("1.25", 1)), attempt(() => decimal.from("5", 29)));
  const price = decimal.from("19.99");
  lines.push(`${price.toFixed(4)} ${price.toFixed(1)} ${price.toNumber()} ${price.scale} ${JSON.stringify({ price })}`);
  return lines.join("\n");
}

console.log(run());
