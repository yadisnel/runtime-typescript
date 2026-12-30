import { textUnescape } from "./native.ts";

/**
 * `s` with its `&`, `<`, `>`, `"` and `'` as references, to write it in HTML.
 * @example
 * ```ts
 * console.log(escapeHtml("<b>")); // &lt;b&gt;
 * ```
 */
export function escapeHtml(s: string): string {
  return s
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll("\"", "&quot;")
    .replaceAll("'", "&#39;");
}

/**
 * `s` with the characters of each reference of HTML in its place.
 * @example
 * ```ts
 * console.log(unescapeHtml("&lt;b&gt; &amp; more")); // <b> & more
 * ```
 */
export function unescapeHtml(s: string): string {
  return textUnescape(s);
}
