import { textUnescape } from "./native.ts";

/** `s` with its `&`, `<`, `>`, `"` and `'` as references, to write it in HTML. */
export function escapeHtml(s: string): string {
  return s
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll("\"", "&quot;")
    .replaceAll("'", "&#39;");
}

/** `s` with the characters of each reference of HTML in its place. */
export function unescapeHtml(s: string): string {
  return textUnescape(s);
}
