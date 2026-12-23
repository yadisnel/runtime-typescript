// `Intl.Collator`, `Intl.RelativeTimeFormat`, `Intl.ListFormat`, `Intl.DisplayNames` and the functions of `Intl`.
function* fruits(): Generator<string> {
  yield "peras";
  yield "higos";
}

export function run(): string {
  const out: string[] = [];
  const words = ["ñu", "nube", "ópera", "oso", "Zorro", "zapato", "árbol", "arce"];
  out.push([...words].sort(new Intl.Collator("es").compare).join());
  out.push(["z", "ö", "a"].sort(Intl.Collator("sv").compare).join(), ["z", "ö"].sort(new Intl.Collator("de").compare).join());
  out.push(["a10", "a2"].sort(new Intl.Collator("en", { numeric: true }).compare).join());
  out.push(String(new Intl.Collator("en", { sensitivity: "base" }).compare("a", "Á")));
  const order = new Intl.Collator("de-u-co-phonebk", { caseFirst: "upper" }).resolvedOptions();
  out.push(`${order.locale} ${order.usage} ${order.sensitivity} ${order.collation} ${order.numeric} ${order.caseFirst}`);

  const relative = new Intl.RelativeTimeFormat("es", { numeric: "auto" });
  out.push(relative.format(-1, "day"), relative.format(3, "weeks"), relative.format(-0, "second"));
  const always = new Intl.RelativeTimeFormat("en", { style: "short" });
  out.push(always.formatToParts(-12, "month").map((p) => `${p.type}:${p.value}:${p.type === "literal" ? "" : p.unit}`).join("|"));
  out.push(`${always.resolvedOptions().style} ${always.resolvedOptions().numeric}`);

  const list = new Intl.ListFormat("es", { type: "conjunction" });
  out.push(list.format(["pan", "agua", "higos"]), list.format(fruits()), list.format([]), list.format(["uno"]));
  out.push(new Intl.ListFormat("en", { type: "disjunction" }).formatToParts(["a", "b"]).map((p) => p.type + p.value).join("|"));
  out.push(`${list.resolvedOptions().type} ${list.resolvedOptions().style}`);

  const regions = new Intl.DisplayNames("es", { type: "region" });
  out.push(`${regions.of("DE")} ${regions.of("XQ")}`);
  out.push(`${new Intl.DisplayNames("es", { type: "region", fallback: "none" }).of("XQ")}`);
  out.push(`${new Intl.DisplayNames("fr", { type: "language" }).of("pt-BR")}`);
  out.push(`${new Intl.DisplayNames("en", { type: "currency" }).of("EUR")}`);
  try {
    regions.of("Germany");
  } catch (error) {
    out.push(error instanceof RangeError ? "RangeError" : "other");
  }

  out.push(Intl.getCanonicalLocales(["en-us", "ES", "iw"]).join(), String(Intl.getCanonicalLocales().length));
  out.push(String(Intl.supportedValuesOf("currency").includes("EUR")), String(Intl.supportedValuesOf("unit").length > 10));
  try {
    Intl.getCanonicalLocales("en us");
  } catch (error) {
    out.push(error instanceof RangeError ? error.message : "other");
  }
  return out.join("\n");
}
