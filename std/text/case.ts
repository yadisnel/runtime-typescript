import { CAPITAL, LETTER, MARK, NOTHING, NUMBER } from "./classes.ts";
import { localeChecked, textClass, textSegments, textTitle } from "./native.ts";
import { WORDS } from "./unicode.ts";

/** The words of a name: `parseHTTPRequest`, `parse_http_request` and `Parse HTTP request` have the same three. */
function wordsOf(s: string): string[] {
  const out: string[] = [];
  let word = "";
  /** The last capital with its marks, when the word has another before: `R` in `HTTPR`, which may start `Request`. */
  let last = "";
  let before = NOTHING;
  for (const c of s) {
    const now = textClass(c.codePointAt(0) ?? 0);
    if (now === MARK && before === NOTHING) {
      // A mark over a separator goes with it.
      continue;
    }
    if (now === MARK) {
      word += c;
      last += last === "" ? "" : c;
      continue;
    }
    const isStart =
      now === NOTHING || (now === CAPITAL && (before === LETTER || before === NUMBER));
    if (isStart && word !== "") {
      out.push(word);
      word = "";
      last = "";
    }
    if (now === LETTER && before === CAPITAL && last !== "") {
      out.push(word.slice(0, word.length - last.length));
      word = last;
    }
    if (now !== NOTHING) {
      last = now === CAPITAL && word !== "" ? c : "";
      word += c;
    }
    before = now;
  }
  if (word !== "") {
    out.push(word);
  }
  return out;
}

/**
 * The words of a text joined `LikeThis`.
 * @example
 * ```ts
 * console.log(pascalCase("user name")); // UserName
 * ```
 */
export function pascalCase(s: string): string {
  return wordsOf(s).map((word) => textTitle(word, "")).join("");
}

/**
 * The words of a text joined `likeThis`.
 * @example
 * ```ts
 * console.log(camelCase("user name")); // userName
 * ```
 */
export function camelCase(s: string): string {
  return wordsOf(s).map((word, i) => (i === 0 ? word.toLowerCase() : textTitle(word, ""))).join("");
}

/**
 * The words of a text joined `like_this`.
 * @example
 * ```ts
 * console.log(snakeCase("userName")); // user_name
 * ```
 */
export function snakeCase(s: string): string {
  return wordsOf(s).map((word) => word.toLowerCase()).join("_");
}

/**
 * The words of a text joined `like-this`.
 * @example
 * ```ts
 * console.log(kebabCase("userName")); // user-name
 * ```
 */
export function kebabCase(s: string): string {
  return wordsOf(s).map((word) => word.toLowerCase()).join("-");
}

/**
 * Each word of `s` with a capital and the rest in lower case, by the rules of `locale`.
 * @example
 * ```ts
 * console.log(titleCase("ada lovelace")); // Ada Lovelace
 * ```
 */
export function titleCase(s: string, locale?: string): string {
  const tag = locale === undefined ? "" : localeChecked(locale);
  return textSegments(s, WORDS).map((segment) => textTitle(segment, tag)).join("");
}
