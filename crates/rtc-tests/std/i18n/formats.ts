import {
  compare,
  displayName,
  formatDate,
  formatList,
  formatNumber,
  formatRelative,
  negotiate,
  plural,
} from "rt:i18n";
import { decimal } from "rt:num";
import { Duration, PlainDate, Timestamp, ZonedDateTime } from "rt:time";

// Numbers, dates, lists and names in three locales (049 FR-004, FR-005, SC-001).

const LOCALES = ["en", "es", "ar"];

function each(show: (locale: string) => string): string {
  return LOCALES.map(show).join(" | ");
}

function negotiated(): string {
  const available = ["en", "es", "pt-BR", "zh-Hant"];
  const headers = [
    "es-MX,es;q=0.9,en;q=0.8",
    "en;q=0.2, pt-br;q=0.7",
    "fr, *;q=0.5",
    "zh-Hant-TW-x-a",
    "pt",
    "es;q=0, en",
    "de;q=2, es;q=0.1",
    "",
    " , ;q=1,ES",
  ];
  return headers.map((header) => negotiate(header, available, "xx")).join();
}

export function run(): string {
  const big: i64 = 9007199254740993;
  const at = Timestamp.parse("2026-12-29T23:30:00Z");
  const zoned = ZonedDateTime.parse("2026-12-30T00:30:00[Europe/Madrid]");
  return [
    each((locale) => formatNumber(1234567.891, { locale })),
    each((locale) => formatNumber(big, { locale })),
    each((locale) => formatNumber(decimal.parse("1234567890123456789.25"), { locale })),
    each((locale) => formatNumber(0.256, { locale, style: "percent" })),
    each((locale) => formatDate(at, { locale, dateStyle: "long", timeZone: "UTC" })),
    each((locale) => formatDate(zoned, { locale, dateStyle: "short", timeStyle: "short" })),
    each((locale) => formatDate(PlainDate.parse("2026-02-01"), { locale, dateStyle: "full" })),
    each((locale) => formatDate(new Date(0), { locale, timeZone: "UTC" })),
    each((locale) => formatList(["a", "b", "c"], { locale })),
    each((locale) => formatList(["a", "b"], { locale, type: "disjunction" })),
    each((locale) => [0, 1, 2, 3, 11, 100].map((n) => plural(n, locale)).join()),
    each((locale) => displayName("DE", "region", locale)),
    each((locale) => displayName("fr", "language", locale)),
    each((locale) => displayName("EUR", "currency", locale)),
    each((locale) => formatRelative(Duration.parse("-3d"), { locale })),
    each((locale) => formatRelative(Duration.hours(26), { locale, numeric: "auto" })),
    each((locale) => formatRelative(Duration.minutes(90), { locale })),
    ["ñu", "zeta", "nube", "Ángel", "abeto"].sort((a, b) => Number(compare(a, b, "es"))).join(),
    `${compare("a", "b", "en")} ${compare("b", "a", "en")} ${compare("a", "a", "en")}`,
    negotiated(),
  ].join("\n");
}
