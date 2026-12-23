import {
  caseFold,
  codePoints,
  displayWidth,
  equalsIgnoreCase,
  graphemeCount,
  graphemes,
  isNormalized,
  normalize,
  words,
} from "rt:text";

function listed<T>(items: Iterator<T>): string {
  const out: string[] = [];
  for (let step = items.next(); step.done !== true; step = items.next()) {
    out.push(`${step.value}`);
  }
  return out.join("|");
}

function thrown(run: () => void): string {
  try {
    run();
    return "nothing";
  } catch (error) {
    return error instanceof RangeError ? `${error.code}` : "another error";
  }
}

export function run(): string {
  return [
    listed(graphemes("ae\u{301}👨‍👩‍👧🇪🇸")),
    `[${listed(graphemes(""))}] ${graphemeCount("ae\u{301}👨‍👩‍👧")} ${graphemeCount("")}`,
    listed(codePoints("a\u{0}日😀")),
    listed(words("It's 3.5, ok — ¿sí?")),
    `${listed(words("one two", "es-ES"))} ${thrown(() => words("one", "es_ES"))}`,
    `${displayWidth("日本 a")} ${displayWidth("👨‍👩‍👧")} ${displayWidth("")}`,
    `${normalize("ﬁ", "NFKC")} ${isNormalized("ñ", "NFC")} ${isNormalized("ñ", "NFD")} ${normalize("ñ", "NFD").length}`,
    `${caseFold("Straße ΣΑΣ")} ${equalsIgnoreCase("STRASSE", "straße")} ${equalsIgnoreCase("a", "á")}`,
  ].join("\n");
}
