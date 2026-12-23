import { escapeHtml, unescapeHtml } from "rt:text";

export function run(): string {
  const text = `<a href="x?a=1&b=2">it's</a>`;
  return [
    escapeHtml(text),
    `${unescapeHtml(escapeHtml(text)) === text}`,
    `[${escapeHtml("")}] ${escapeHtml("año")} ${escapeHtml("&amp;")}`,
    unescapeHtml("&eacute;&#233;&#xe9; &notit; &unknown; &amp;lt; &NotEqualTilde; &#128;"),
  ].join("\n");
}
