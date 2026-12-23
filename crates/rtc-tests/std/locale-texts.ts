// @tz: Europe/Madrid
// `toLocaleString` and `localeCompare`, which are those of `Intl` (019 FR-006, FR-010, FR-014).
class Money {
  constructor(readonly cents: number) {}
  toLocaleString(): string {
    return `${this.cents} c`;
  }
}
class Plain {
  constructor(readonly name: string) {}
  toString(): string {
    return `<${this.name}>`;
  }
}

export function run(): string {
  const out: string[] = [];
  out.push((12345.678).toLocaleString("es"), (0.256).toLocaleString("es", { style: "percent" }));
  out.push((1e21).toLocaleString("en-US"), Number.NaN.toLocaleString("es"), (-0).toLocaleString("en"));
  out.push(12345678901234567890n.toLocaleString("de"), 5n.toLocaleString("es", { style: "currency", currency: "EUR" }));

  const date = new Date(Date.UTC(2026, 11, 23, 9, 5, 7));
  out.push(date.toLocaleString("es"), date.toLocaleDateString("es"), date.toLocaleTimeString("es"));
  out.push(date.toLocaleDateString("es", { dateStyle: "full" }), date.toLocaleTimeString("en-US", { timeStyle: "short" }));
  out.push(date.toLocaleString("de", { timeZone: "Asia/Tokyo" }), date.toLocaleDateString("es", { hour: "numeric" }));
  out.push(new Date(Number.NaN).toLocaleString("es"));

  out.push([1234.5, 2, 1e6].toLocaleString("de"), [1n, 20000n].toLocaleString("de"));
  out.push([date, date].toLocaleString("es", { year: "numeric" }));
  out.push(["a", "b"].toLocaleString(), [true, null, undefined].toLocaleString());
  out.push([[1234.5, 1], [2]].toLocaleString("de"));
  const mixed: (string | number | Date | null)[] = ["x", 1234.5, date, null];
  out.push(mixed.toLocaleString("de", { year: "numeric" }));
  out.push([new Money(3), new Money(4)].toLocaleString(), [new Plain("p")].toLocaleString());
  out.push([{ a: 1 }].toLocaleString());
  out.push(new Float64Array([1234.5, 2]).toLocaleString("de"), new BigInt64Array([12345n]).toLocaleString("de"));

  out.push(`${"a".localeCompare("b")} ${"b".localeCompare("a")} ${"a".localeCompare("a")}`);
  out.push(["oso", "ñu", "nube", "Árbol", "arce"].sort((a, b) => a.localeCompare(b, "es")).join());
  out.push(["a10", "a2"].sort((a, b) => a.localeCompare(b, "es", { numeric: true })).join());
  out.push(`${"a".localeCompare("Á", "es", { sensitivity: "base" })} ${"z".localeCompare("ö", ["sv"])}`);
  try {
    (1).toLocaleString("es_ES");
  } catch (error) {
    out.push(error instanceof RangeError ? "RangeError" : "other");
  }
  return out.join("\n");
}
