// `decimal` (022 FR-004): how a value is made, shown and compared, and the errors.

import { decimal, i64, type RoundingMode } from "rt:num";

function told(run: () => string): string {
  try {
    return run();
  } catch (error) {
    return error instanceof RangeError || error instanceof SyntaxError ? `${error.name} ${error.code}` : "another error";
  }
}

const MODES: readonly RoundingMode[] = ["half-even", "half-up", "half-down", "up", "down", "ceil", "floor"];
export function run(): string {
  const out: string[] = [];
  out.push(`${decimal.from("0.1").add(decimal.from("0.2"))}`);
  out.push(`${decimal.from("2.675").round(2)} ${decimal.fromNumber(2.675, 2)}`);
  out.push(`${decimal.from(1999, 2)} ${decimal.from(-7n)} ${decimal.from("1.5e3")} ${decimal.from(i64.MIN)}`);
  out.push(`${decimal.ZERO} ${decimal.ONE} ${decimal.parse("-0.00")} ${decimal.fromNumber(-0, 1)}`);

  const price = decimal.from("19.99");
  const three = decimal.from(3);
  out.push(`${price.mul(three)} ${price.sub(three)} ${price.neg()} ${price.neg().abs()} ${price.rem(three)}`);
  out.push(`${decimal.ONE.div(three)} ${price.div(three, 2)} ${price.div(three, 2, "up")} ${decimal.from(6).div(three)}`);

  for (const mode of MODES) {
    const shown = ["2.5", "-2.5", "3.5", "2.4", "-2.6"].map((text) => `${decimal.from(text).round(0, mode)}`);
    out.push(`${mode}: ${shown.join(" ")}`);
  }

  const short = decimal.from("1.5");
  const long = decimal.from("1.500");
  out.push(`${short.compare(long)} ${short.equals(long)} ${short.compare(three)} ${three.compare(short)}`);
  out.push(`${short.lt(three)} ${short.lte(long)} ${short.gt(three)} ${short.gte(long)} ${short.lt(long)}`);
  out.push(`${long.scale} ${long.sign()} ${long.neg().sign()} ${decimal.ZERO.sign()} ${decimal.parse("0.0").isZero()} ${long.isZero()}`);
  out.push(`${short.toFixed(3)} ${three.toFixed(2)} ${three.toFixed(0)} ${price.toFixed(1)} ${price.toFixed(1, "down")}`);
  out.push(`${price.toNumber()} ${price.toI64()} ${price.toI64("down")} ${short.neg().toI64()}`);
  out.push(JSON.stringify({ price, prices: [short, long] }));

  out.push(told(() => `${decimal.from("1,5")}`));
  out.push(told(() => `${decimal.from("1.234", 2)}`));
  out.push(told(() => `${decimal.from("1e28")}`));
  out.push(told(() => `${decimal.fromNumber(Number.NaN, 2)}`));
  out.push(told(() => `${price.div(decimal.ZERO)}`));
  out.push(told(() => `${price.div(three, -1)}`));
  out.push(told(() => `${price.rem(decimal.ZERO)}`));
  out.push(told(() => `${price.round(29)}`));
  out.push(told(() => `${decimal.from("1e19").toI64()}`));

  const good = decimal.tryParse("12.50");
  const bad = decimal.tryParse("twelve");
  out.push(good.isOk() ? `${good.value}` : "no value");
  out.push(bad.isErr() ? bad.error.name : "a value");
  return out.join("\n");
}
