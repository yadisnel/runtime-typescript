// The types of the namespace `Intl`, which a program names with the namespace alone.
const euros = new Intl.NumberFormat("es", { style: "currency", currency: "EUR" });
const options: Intl.NumberFormatOptions = { style: "decimal" };
const plain: Intl.NumberFormat = Intl.NumberFormat("en", options);
const text: string = plain.format(12n);
const order: Intl.Collator = new Intl.Collator(["es", "en"]);
["b", "a"].sort(order.compare);
interface Money extends Intl.NumberFormatOptions {
  currency: string;
}
const money: Money = { style: "currency", currency: "EUR" };
const wrong: Intl.NumberFormat = 3;
const none: Intl.Nothing = 3;
const style: Intl.NumberFormatOptions = { style: "x" };
const hidden: Intl$NumberFormat = 3;
const locale: number = euros.resolvedOptions().locale;
for (const part of new Intl.Segmenter("es").segment("hola")) {
  const segment: number = part.segment;
}
new Date().toLocaleString("es", { dateStyle: "short", month: 3 });
(3).toLocaleString("es", { style: "money" });
"a".localeCompare("b", "es", { sensitivity: "low" });
const segments: Intl.SegmentIterator<string> = 5;
const list: string = new Intl.ListFormat("es").format([1, 2]);
new Intl.RelativeTimeFormat("es").format(1, "moon");
new Intl.PluralRules("es").select("1");
new Intl.DateTimeFormat("es", { dateStyle: "tiny" });
Intl.supportedValuesOf("colour");
const canonical: number[] = Intl.getCanonicalLocales("es");
{
  const Intl = { NumberFormat: 1 };
  const shadowed: Intl.NumberFormat = Intl.NumberFormat;
}
