// Numbers, dates, lists, plurals and the order of words in several languages.

const NUMBERS = [0, -0, 1234.5, -1234567.891, 0.005, 1e21, NaN, -Infinity];
const WORDS = ["zebra", "Ärger", "apfel", "Zoo", "ñu", "nube", "oso", "été", "a10", "a9"];

export function run(): string {
  const lines: string[] = [];
  for (const locale of ["en-US", "es-ES", "de-DE", "fr-FR", "ja-JP"]) {
    const plain = new Intl.NumberFormat(locale);
    const money = new Intl.NumberFormat(locale, { style: "currency", currency: "EUR" });
    const short = new Intl.NumberFormat(locale, { notation: "compact" });
    const share = new Intl.NumberFormat(locale, { style: "percent", maximumFractionDigits: 1 });
    lines.push(NUMBERS.map((n) => plain.format(n)).join("; "), NUMBERS.slice(0, 5).map((n) => money.format(n)).join("; "));
    lines.push([999, 1500, 12345678].map((n) => short.format(n)).join("; "), share.format(0.1234));
    const day = new Intl.DateTimeFormat(locale, { dateStyle: "full", timeStyle: "medium", timeZone: "Europe/Madrid" });
    const numeric = new Intl.DateTimeFormat(locale, { timeZone: "UTC" });
    lines.push(day.format(1798540245000), numeric.format(0));
    lines.push([...WORDS].sort(new Intl.Collator(locale, { numeric: true }).compare).join());
    lines.push(new Intl.ListFormat(locale).format(["a", "b", "c"]));
  }
  const plural = new Intl.PluralRules("en", { type: "ordinal" });
  lines.push([1, 2, 3, 4, 11, 21].map((n) => plural.select(n)).join());
  const ago = new Intl.RelativeTimeFormat("es", { numeric: "auto" });
  lines.push(ago.format(-1, "day"), ago.format(3, "hour"), new Intl.DisplayNames("es", { type: "region" }).of("FR") ?? "");
  return lines.join("\n");
}

console.log(run());
