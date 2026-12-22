// The members of `String` that use the tables of Unicode.

function codes(text: string): string {
  const out: number[] = [];
  for (const symbol of text) {
    out.push(symbol.codePointAt(0) ?? -1);
  }
  return out.join();
}

function forms(text: string): string {
  const all = [text.normalize("NFC"), text.normalize("NFD"), text.normalize("NFKC"), text.normalize("NFKD")];
  return all.map(codes).join(" ");
}

function thrown(work: () => string): string {
  try {
    return work();
  } catch (error) {
    return error instanceof RangeError ? error.name : "another";
  }
}

export function run(): string {
  const list = ["tr", "en"];
  const none: string[] = [];
  const parts = [
    forms("\u1e9b\u0323"),
    forms("plain"),
    codes("n\u0303".normalize()),
    codes("a\ud800\u00f1".normalize("NFD")),
    "title".toLocaleUpperCase("tr-TR"),
    "TITLE".toLocaleLowerCase("az"),
    "title".toLocaleUpperCase(list),
    "title".toLocaleUpperCase(none),
    "Stra\u00dfe".toLocaleUpperCase(),
    "\u039f\u03a3".toLocaleLowerCase("en"),
    thrown(() => "a".normalize("nfc")),
    thrown(() => "a".toLocaleUpperCase("es_ES")),
    thrown(() => "a".toLocaleLowerCase(["x", "es"])),
  ];
  return parts.join("\n");
}
