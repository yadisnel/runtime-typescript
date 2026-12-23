// `Intl.NumberFormat` and `Intl.PluralRules`: texts, parts, ranges and the options that they resolve.
export function run(): string {
  const out: string[] = [];
  const euros = new Intl.NumberFormat("es", { style: "currency", currency: "EUR" });
  out.push(euros.format(12345.5), euros.format(-0), euros.format(12345678901234567890n), euros.format("0.005"));
  const { format } = Intl.NumberFormat("en-US", { maximumFractionDigits: 1 });
  out.push([1234.56, 0.04, -0.04, NaN, Infinity].map((value) => format(value)).join(" "));
  out.push(new Intl.NumberFormat().format(1e21), new Intl.NumberFormat("de-CH").format(1234567.891));
  out.push(new Intl.NumberFormat("ar-EG").format(1234.5), new Intl.NumberFormat("en-IN").format(12345678));
  const compact = new Intl.NumberFormat("es", { notation: "compact", compactDisplay: "long" });
  out.push(compact.format(1500000), compact.format(2300));
  out.push(new Intl.NumberFormat("fr", { style: "unit", unit: "kilometer-per-hour" }).format(120));
  out.push(new Intl.NumberFormat("en", { style: "percent", signDisplay: "exceptZero" }).format(0.256));
  out.push(euros.formatToParts(-1234.5).map((part) => `${part.type}:${part.value}`).join("|"));
  out.push(new Intl.NumberFormat("en").formatToParts().map((part) => part.type + part.value).join("|"));
  out.push(euros.formatRange(3, 5));
  out.push(euros.formatRangeToParts(3, 5n).map((part) => `${part.source}:${part.value}`).join("|"));
  try {
    euros.formatRange(NaN, 1);
  } catch (error) {
    out.push(error instanceof RangeError ? "RangeError" : "other");
  }
  try {
    new Intl.NumberFormat("es", { style: "currency" });
  } catch (error) {
    out.push(error instanceof TypeError ? "TypeError" : "other");
  }
  try {
    new Intl.NumberFormat("es_ES");
  } catch (error) {
    out.push(error instanceof RangeError ? error.message.slice(0, 36) : "other");
  }
  try {
    new Intl.NumberFormat("es", { maximumFractionDigits: 101 });
  } catch (error) {
    out.push(error instanceof RangeError ? "RangeError" : "other");
  }
  const resolved = euros.resolvedOptions();
  out.push(`${resolved.locale} ${resolved.numberingSystem} ${resolved.style} ${resolved.currency}`);
  out.push(`${resolved.minimumFractionDigits} ${resolved.maximumFractionDigits} ${resolved.useGrouping}`);
  out.push(`${resolved.minimumSignificantDigits} ${resolved.unit} ${"unit" in resolved} ${"currency" in resolved}`);
  out.push(String(new Intl.NumberFormat("es", { useGrouping: false }).resolvedOptions().useGrouping));
  out.push(Intl.NumberFormat.supportedLocalesOf(["es-MX", "qq", "de"]).join());

  const ordinal = new Intl.PluralRules("en", { type: "ordinal" });
  out.push([1, 2, 3, 4, 11, 21].map((value) => ordinal.select(value)).join());
  const polish = new Intl.PluralRules("pl");
  out.push([0, 1, 2, 5, 22, 1.5].map((value) => polish.select(value)).join());
  out.push(polish.resolvedOptions().pluralCategories.join(), polish.resolvedOptions().type);
  out.push(new Intl.PluralRules("sl").selectRange(102, 201));
  out.push(new Intl.PluralRules("en", { minimumFractionDigits: 1 }).select(1));
  out.push(Intl.PluralRules.supportedLocalesOf("ga").join());
  return out.join("\n");
}
