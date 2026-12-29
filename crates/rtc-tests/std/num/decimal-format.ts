// `decimal.prototype.format` (022 FR-004): the text that `Intl.NumberFormat` gives to the digits of the value.

import { decimal } from "rt:num";

const VALUES = ["0", "-0.00", "0.1", "1.50", "-1234.565", "1234567890123456789.123456789", "9999999999999999999999999.995",
  "0.0000000000000000000000000001", "9999999999999999999999999999", "2.5", "3.5", "-0.004"];
const LOCALES = ["en", "es", "de", "fr", "en-IN"];
const OPTIONS: readonly Intl.NumberFormatOptions[] = [
  {},
  { style: "currency", currency: "EUR" },
  { style: "currency", currency: "JPY", currencyDisplay: "code" },
  { style: "percent", maximumFractionDigits: 28 },
  { maximumFractionDigits: 28, useGrouping: false },
  { minimumFractionDigits: 2, maximumFractionDigits: 2, signDisplay: "exceptZero" },
  { maximumSignificantDigits: 20 },
  { maximumFractionDigits: 0, roundingMode: "halfEven" },
  { notation: "compact" },
  { style: "unit", unit: "kilogram" },
];

function told(run: () => string): string {
  try {
    return run();
  } catch (error) {
    return error instanceof RangeError || error instanceof TypeError ? error.name : "another error";
  }
}

export function run(): string {
  const out: string[] = [];
  for (const options of OPTIONS) {
    for (const text of VALUES) {
      const value = decimal.from(text);
      out.push(LOCALES.map((locale) => value.format(locale, options)).join(" | "));
    }
  }
  const price = decimal.from("1234.5");
  out.push(price.format("es"));
  out.push(told(() => price.format("not a locale")));
  out.push(told(() => price.format("en", { style: "currency" })));
  out.push(told(() => price.format("en", { maximumFractionDigits: 200 })));
  return out.join("\n");
}
