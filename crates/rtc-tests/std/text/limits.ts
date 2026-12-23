import {
  camelCase,
  dedent,
  displayWidth,
  equalsIgnoreCase,
  escapeHtml,
  graphemeCount,
  indent,
  isNormalized,
  levenshtein,
  normalize,
  shorten,
  similarity,
  slugify,
  titleCase,
  unescapeHtml,
  wrap,
} from "rt:text";

function shown(...texts: string[]): string {
  return texts.map((text) => JSON.stringify(text)).join(" ");
}

/** The functions of `rt:text` with an empty text, a width of nothing and a number below zero. */
export function run(): string {
  return [
    shown(shorten("", 3), shorten("ab", -1), shorten("abc", 1, ""), shorten("abc", 3, "")),
    shown(wrap("", 5), wrap("ab cd", 0), wrap("ab cd", -4), wrap("a\n", 5)),
    shown(wrap("ab", 0, { breakWords: true }), wrap("日本", 1, { breakWords: true }), wrap("a b", 3, { indent: "long " })),
    shown(dedent(""), dedent("a"), dedent("  \n \t"), dedent("\n  a\n"), indent("", "> "), indent("a\n", "> ")),
    shown(slugify(""), slugify("---"), slugify("a b", { separator: "" }), slugify("ab", { maxLength: -1 })),
    shown(slugify("a b", { maxLength: 2 }), slugify("a b", { maxLength: 3 }), slugify("-a-", { separator: "--" })),
    shown(camelCase("_"), titleCase(""), escapeHtml("'\""), unescapeHtml(""), unescapeHtml("&"), unescapeHtml("&#;")),
    shown(normalize("", "NFKD")) + ` ${isNormalized("", "NFC")} ${equalsIgnoreCase("", "")} ${equalsIgnoreCase("", "a")}`,
    `${graphemeCount("\r\n")} ${graphemeCount("\n\r")} ${displayWidth("\u{301}")} ${displayWidth("e\u{301}")}`,
    `${levenshtein("", "")} ${levenshtein("ab", "ba")} ${similarity("ab", "")} ${similarity("abcde", "abcde")}`,
  ].join("\n");
}
