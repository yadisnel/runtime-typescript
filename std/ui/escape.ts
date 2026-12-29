// What a page may have in each place of its HTML (042 FR-003).

const AMPERSAND = /&/g;
const LESS = /</g;
const GREATER = />/g;
const QUOTE = /"/g;
/** What the URL standard does not read at the start of a URL, and in any place of it. */
const LEADING = /^[\u0000-\u0020]+/;
const IGNORED = /[\t\n\r]/g;
const SCHEME = /^([a-z][a-z0-9+.-]*):/i;
/** The `data:` URLs that are no program and no page. */
const MEDIA = /^data:(?:image|audio|video|font)\//i;
const REFUSED = "about:blank";
/** No name of an attribute has one of these. */
const NO_NAME = /[\s"'<>/=\u0000-\u001f\u007f]/;
const NO_STYLE = /[;{}<\u0000-\u001f]|url\s*\(/i;
const CAPITAL = /[A-Z]/g;

export function escapedText(text: string): string {
  return text.replace(AMPERSAND, "&amp;").replace(LESS, "&lt;").replace(GREATER, "&gt;");
}

export function escapedValue(text: string): string {
  return escapedText(text).replace(QUOTE, "&quot;");
}

/**
 * The URL that a page has in place of `url`: one that runs a program is left out. A `data:` one stays only where a file
 * is shown, `isMedia`, and when it is an image, a sound, a video or a font.
 */
export function safeUrl(url: string, isMedia: boolean): string {
  const read = url.replace(LEADING, "").replace(IGNORED, "");
  const scheme = SCHEME.exec(read)?.[1]?.toLowerCase();
  const isRun =
    scheme === "javascript" ||
    scheme === "vbscript" ||
    (scheme === "data" && !(isMedia && MEDIA.test(read)));
  return isRun ? REFUSED : url;
}

/** Whether `name` can be the name of an attribute. A handler that is a text is not. */
export function isAttribute(name: string): boolean {
  return name !== "" && !NO_NAME.test(name) && !name.toLowerCase().startsWith("on");
}

/** The properties of CSS whose numbers have no unit. */
const NO_UNIT = new Set([
  "animation-iteration-count",
  "aspect-ratio",
  "column-count",
  "columns",
  "fill-opacity",
  "flex",
  "flex-grow",
  "flex-shrink",
  "font-weight",
  "grid-area",
  "grid-column",
  "grid-row",
  "line-height",
  "opacity",
  "order",
  "orphans",
  "scale",
  "stroke-opacity",
  "tab-size",
  "widows",
  "z-index",
  "zoom",
]);

/** The text of a declaration of a style, or none when its value could end it. A number has pixels as its unit. */
export function declaration(name: string, given: string | number): string {
  const written = name.startsWith("--")
    ? name
    : name.replace(CAPITAL, (letter) => `-${letter.toLowerCase()}`);
  const hasUnit =
    typeof given === "number" && given !== 0 && !written.startsWith("--") && !NO_UNIT.has(written);
  const value = hasUnit ? `${given}px` : String(given);
  if (value === "" || NO_STYLE.test(value) || NO_STYLE.test(written) || written.includes(":")) {
    return "";
  }
  return `${written}:${value};`;
}
