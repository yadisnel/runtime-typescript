import { MARK } from "./classes.ts";
import { localeChecked, numberOf, textClass, wholeOf } from "./native.ts";

/** The letters without a decomposition that ends in ASCII, and what each one becomes. */
const LETTERS =
  "ßæœøđðþłıħŋŧĸſə" +
  "αβγδεζηθικλμνξοπρσςτυφχψω" +
  "абвгдеёжзийклмнопрстуфхцчшщъыьэюяіїєґўђјљњћџѓќѕ";
const IN_ASCII = (
  "ss ae oe o d d th l i h ng t k s e " +
  "a v g d e z i th i k l m n x o p r s s t y f ch ps o " +
  "a b v g d e e zh z i y k l m n o p r s t u f kh ts ch sh shch - y - e yu ya i yi ye g u dj j lj nj c dz gj kj dz"
).split(" ");
/** What a letter that has no sound becomes in `IN_ASCII`. */
const SILENT = "-";

/** How `slugify` writes a text. */
export interface SlugOptions {
  /** What goes between two words: `-` when it is not given. */
  separator?: string;
  /** Whether the slug is in lower case, as it is when it is not given. */
  lower?: boolean;
  /** The most characters that the slug has. */
  maxLength?: i64;
  /** In German `ä`, `ö` and `ü` become `ae`, `oe` and `ue`. */
  locale?: string;
}

function isAsciiWord(c: string): boolean {
  return (c >= "a" && c <= "z") || (c >= "0" && c <= "9");
}

/** The ASCII letters that `c` becomes, in lower case; empty when it has none. */
function inAscii(c: string): string {
  const at = LETTERS.indexOf(c);
  return at < 0 ? "" : (IN_ASCII[at] ?? "");
}

function umlauts(s: string): string {
  const pairs = ["ä", "ae", "ö", "oe", "ü", "ue", "Ä", "Ae", "Ö", "Oe", "Ü", "Ue"];
  let out = s.normalize("NFC");
  for (let i = 0; i < pairs.length; i += 2) {
    out = out.replaceAll(pairs[i] ?? "", pairs[i + 1] ?? "");
  }
  return out;
}

/** The words of `s` in ASCII. */
function asciiWords(s: string): string[] {
  const out: string[] = [];
  let word = "";
  const add = (c: string): boolean => {
    const lower = c.toLowerCase();
    const text = isAsciiWord(lower) ? lower : inAscii(lower);
    if (text !== "" && text !== SILENT) {
      word += c === lower ? text : text.slice(0, 1).toUpperCase() + text.slice(1);
    }
    return text !== "";
  };
  for (const c of s.normalize("NFC")) {
    if (add(c)) {
      continue;
    }
    // Neither the letter as it is nor its parts: it ends the word.
    let isLetter = false;
    for (const part of c.normalize("NFKD")) {
      const isMark = textClass(part.codePointAt(0) ?? 0) === MARK;
      isLetter = isMark || add(part) || isLetter;
    }
    if (!isLetter && word !== "") {
      out.push(word);
      word = "";
    }
  }
  if (word !== "") {
    out.push(word);
  }
  return out;
}

/**
 * `s` as a part of a URL: its letters in ASCII, and `separator` where there is anything else.
 * @example
 * ```ts
 * console.log(slugify("Ñandú & Co")); // nandu-co
 * ```
 */
export function slugify(s: string, options: SlugOptions = {}): string {
  const separator = options.separator ?? "-";
  const locale = options.locale === undefined ? "" : localeChecked(options.locale).toLowerCase();
  const isGerman = locale === "de" || locale.startsWith("de-");
  const parts = asciiWords(isGerman ? umlauts(s) : s);
  const all = parts.join(separator);
  const slug = (options.lower ?? true) ? all.toLowerCase() : all;
  const most = options.maxLength;
  if (most === undefined || wholeOf(slug.length) <= most) {
    return slug;
  }
  const cut = slug.slice(0, numberOf(most < 0 ? 0 : most));
  return separator !== "" && cut.endsWith(separator)
    ? cut.slice(0, cut.length - separator.length)
    : cut;
}
