// `Intl.DateTimeFormat`: texts, parts, ranges, time zones and the options that it resolves.
export function run(): string {
  const out: string[] = [];
  const time = Date.UTC(2026, 11, 23, 10, 5, 7, 42);
  const date = new Date(time);
  out.push(new Intl.DateTimeFormat("es").format(date), new Intl.DateTimeFormat().format(time));
  const long = new Intl.DateTimeFormat("es", { dateStyle: "full", timeStyle: "short", timeZone: "Europe/Madrid" });
  out.push(long.format(date));
  out.push([time, time + 86400000].map(new Intl.DateTimeFormat("en-GB").format).join());
  const parts = new Intl.DateTimeFormat("en-US", { hour: "numeric", minute: "2-digit", timeZoneName: "short" });
  out.push(parts.formatToParts(date).map((part) => `${part.type}:${part.value}`).join("|"));
  out.push(long.formatRange(date, time + 7200000));
  const english = new Intl.DateTimeFormat("en", { dateStyle: "long", timeStyle: "short", timeZone: "UTC" });
  out.push(`${english.formatRange(date, time)} ${english.formatRange(date, time) === english.format(date)}`);
  out.push(parts.formatRangeToParts(time, time + 60000).map((part) => `${part.source}:${part.value}`).join("|"));
  out.push(new Intl.DateTimeFormat("ja-JP-u-ca-japanese", { dateStyle: "long" }).format(date));
  out.push(new Intl.DateTimeFormat("ar-SA", { dateStyle: "long" }).format(date));
  out.push(new Intl.DateTimeFormat("de", { weekday: "short", month: "long", day: "numeric" }).format(date));
  const exact = { minute: "2-digit", second: "2-digit", fractionalSecondDigits: 3 } as const;
  out.push(new Intl.DateTimeFormat("en", { hour: "numeric", hour12: false, ...exact }).format(date));
  try {
    new Intl.DateTimeFormat("es").format(new Date(NaN));
  } catch (error) {
    out.push(error instanceof RangeError ? "RangeError" : "other");
  }
  try {
    new Intl.DateTimeFormat("es", { timeZone: "Mars/Olympus" });
  } catch (error) {
    out.push(error instanceof RangeError ? "RangeError" : "other");
  }
  const resolved = long.resolvedOptions();
  out.push(`${resolved.locale} ${resolved.calendar} ${resolved.numberingSystem} ${resolved.timeZone}`);
  out.push(`${resolved.dateStyle} ${resolved.timeStyle} ${resolved.hourCycle} ${resolved.hour12} ${"year" in resolved}`);
  const usual = new Intl.DateTimeFormat("en").resolvedOptions();
  out.push(`${usual.year} ${usual.month} ${usual.day} ${usual.timeZone} ${"hourCycle" in usual}`);
  out.push(Intl.DateTimeFormat.supportedLocalesOf(["ca", "xx-invalid"]).join());
  out.push(typeof Intl.DateTimeFormat("es").format());
  // JD-141 and JD-142: the answers of the reference engine, which are not those of the standard.
  const hours = new Intl.DateTimeFormat("ja", { hour: "numeric", hour12: true }).resolvedOptions();
  const zones = ["Etc/GMT", "America/Yellowknife"].map(
    (timeZone) => new Intl.DateTimeFormat("en", { timeZone }).resolvedOptions().timeZone,
  );
  out.push(`${hours.hourCycle} ${zones.join()}`);
  return out.join("\n");
}
