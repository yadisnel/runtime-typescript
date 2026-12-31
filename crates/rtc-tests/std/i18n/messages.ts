import { defineMessages, type Messages } from "rt:i18n";
import { decimal } from "rt:num";
import { Timestamp } from "rt:time";

// The messages of an application in three locales.

const en = {
  hello: "Hello, {name}!",
  cart: {
    title: "Your cart",
    items: "{count, plural, =0 {Nothing yet} one {# item} other {# items}}",
    place: "{n, selectordinal, one {#st} two {#nd} few {#rd} other {#th}}",
  },
  guests: "{n, plural, offset:1 =0 {Nobody} =1 {{host}} one {{host} and # more} other {{host} and # more}}",
  owner: "{gender, select, female {her {what}} male {his {what}} other {their {what}}}",
  quotes: "It''s '{name}' and it's # {name}",
  hashes: "{n, plural, other {'#' is #}}",
  sum: "{total, number, ::currency/EUR} of {part, number, percent}, {whole, number, integer}, {big, number, ::compact-short}",
  day: "{at, date, long}",
  late: "Only in English",
};

const texts = defineMessages(en, {
  es: {
    hello: "¡Hola, {name}!",
    cart: { title: "Tu cesta", items: "{count, plural, one {# artículo} other {# artículos}}" },
    day: "{at, date, long}",
    sum: "{total, number, ::currency/EUR}",
  },
  ar: {
    cart: {
      items: "{count, plural, zero {لا عناصر} one {عنصر واحد} two {عنصران} few {# عناصر} many {# عنصرًا} other {# عنصر}}",
    },
  },
});

const english = defineMessages({ left: "{n, plural, one {# item} other {# items}}" }, {});

function items(of: Messages<typeof en>, locale: string): string {
  return [0, 1, 2, 5, 11, 100].map((count) => of.t("cart.items", { count }, locale)).join(" | ");
}

function refused(run: () => string): string {
  try {
    return run();
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code} ${error.message}` : "another";
  }
}

function broken(): string {
  const wrong = ["{", "a } b", "{n, plural, one {x}}", "{n, colour}", "{n, number, loud}", "{ }", "{n, plural, lots {x} other {y}}"];
  return wrong.map((text) => {
    const made = defineMessages({ text }, {});
    return refused(() => made.t("text", { n: 1 }, "en"));
  }).join("\n");
}

function missing(): string {
  const text: string = "{n, plural, other {#}} {who}";
  const made = defineMessages({ text }, {});
  return [
    refused(() => made.t("text", {}, "en")),
    refused(() => made.t("text", { n: "one", who: "a" }, "en")),
  ].join("\n");
}

export function run(): string {
  const at = Timestamp.parse("2026-12-29T12:00:00Z");
  const out = [
    texts.t("hello", { name: "Ann" }, "en"),
    texts.t("hello", { name: "Ann" }, "es"),
    texts.t("hello", { name: "Ann" }, "es-MX"),
    texts.t("hello", { name: "Ann" }, "fr"),
    texts.t("cart.title", undefined, "ar"),
    items(texts, "en"),
    items(texts, "es"),
    items(texts, "ar"),
    [1, 2, 3, 4, 11, 21].map((n) => texts.t("cart.place", { n }, "en")).join(" "),
    [0, 1, 2, 4].map((n) => texts.t("guests", { n, host: "Bo" }, "en")).join(", "),
    ["female", "male", "x"].map((gender) => texts.t("owner", { gender, what: "bag" }, "en")).join(),
    texts.t("quotes", { name: "Ann" }, "en"),
    texts.t("hashes", { n: 3 }, "en"),
    texts.t("sum", { total: 1234.5, part: 0.25, whole: 2.7, big: 15300 }, "en"),
    texts.t("sum", { total: 1234.5 }, "es"),
    texts.t("day", { at }, "en"),
    texts.t("day", { at }, "es"),
    texts.t("late", undefined, "es"),
    broken(),
    missing(),
    // A decimal and an integer of 64 bits keep their digits.
    texts.t("sum", { total: decimal.from("90071992547409.93") }, "es"),
    texts.t("hashes", { n: 9_007_199_254_740_993n }, "en"),
    // A text without a translation has the plurals of its own language: zero is singular in French.
    texts.t("cart.items", { count: 1 }, "fr"),
    english.t("left", { n: 0 }, "fr"),
    english.t("left", { n: 1 }, "ja"),
    `${texts.has("late", "es")} ${texts.has("late", "en")} ${texts.has("nothing", "en")} ${texts.has("cart.title", "es-AR")}`,
  ];
  return out.join("\n");
}
