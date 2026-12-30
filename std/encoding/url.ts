// The parts of a URL (RFC 3986) and forms (the URL standard) as text.

import { formPairs, formText } from "../web/native.ts";

/** What `encodeURIComponent` leaves as it is and RFC 3986 reserves. */
const RESERVED = [["!", "%21"], ["'", "%27"], ["(", "%28"], [")", "%29"], ["*", "%2A"]] as const;

/**
 * `s` with every character that RFC 3986 does not call unreserved as the escapes of its UTF-8.
 * @example
 * ```ts
 * console.log(url.encodeComponent("a b&c")); // a%20b%26c
 * ```
 */
export function encodeComponent(s: string): string {
  let text = encodeURIComponent(s);
  for (const [character, escape] of RESERVED) {
    if (text.includes(character)) {
      text = text.replaceAll(character, escape);
    }
  }
  return text;
}

/**
 * The text of a part of an address. Throws when its escapes are malformed.
 * @example
 * ```ts
 * console.log(url.decodeComponent("a%20b%26c")); // a b&c
 * ```
 */
export function decodeComponent(s: string): string {
  return decodeURIComponent(s);
}

/**
 * The pairs as a form sends them in the body of a request.
 * @example
 * ```ts
 * console.log(url.encodeForm([["name", "Ada L"], ["page", "2"]])); // name=Ada+L&page=2
 * ```
 */
export function encodeForm(pairs: Iterable<readonly [string, string]>): string {
  const texts: string[] = [];
  for (const [name, value] of pairs) {
    texts.push(name, value);
  }
  return formText(texts);
}

/**
 * The pairs of the body that a form sent, in their order.
 * @example
 * ```ts
 * const [first] = url.decodeForm("name=Ada+L&page=2");
 * console.log(first?.[1]); // Ada L
 * ```
 */
export function decodeForm(s: string): [string, string][] {
  const texts = formPairs(s);
  const pairs: [string, string][] = [];
  for (let at = 0; at + 1 < texts.length; at += 2) {
    pairs.push([texts[at] ?? "", texts[at + 1] ?? ""]);
  }
  return pairs;
}
