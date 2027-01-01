// What a page may have in each place of its HTML.

const AMPERSAND = /&/g;
const LESS = /</g;
const GREATER = />/g;
const QUOTE = /"/g;
/** One that is written as it is would be read as a line feed. */
const CARRIAGE_RETURN = /\r/g;
/** What the URL standard does not read at the start of a URL, and in any place of it. */
const LEADING = /^[\u0000-\u0020]+/;
const IGNORED = /[\t\n\r]/g;
const SCHEME = /^([a-z][a-z0-9+.-]*):/i;
/** The `data:` URLs that are no program and no page. */
const MEDIA = /^data:(?:image|audio|video|font)\//i;
const REFUSED = "about:blank";
/** No name of an attribute has one of these. */
const NO_NAME = /[\s"'<>/=\u0000-\u001f\u007f]/;
/** What could end a declaration, and the functions that ask for a file. */
const NO_STYLE = /[;{}<\u0000-\u001f]|(?:url|src|image|image-set)\s*\(/i;
const CAPITAL = /[A-Z]/g;

export function escapedText(text: string): string {
  return text
    .replace(AMPERSAND, "&amp;")
    .replace(LESS, "&lt;")
    .replace(GREATER, "&gt;")
    .replace(CARRIAGE_RETURN, "&#13;");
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

/** The value that the attribute `name`, which holds a URL, has in place of `value`. */
export function safeValue(name: string, value: string): string {
  const isMedia = name === "src" || name === "poster";
  const all = name === "values" ? value.split(";") : [value];
  return all.map((one) => safeUrl(one, isMedia)).join(";");
}

/** The list of the URLs of an image, each with its size, that a page has in place of `value`. */
export function safeUrls(value: string): string {
  const safe = value.split(", ").map((one) => {
    const trimmed = one.trim();
    const end = trimmed.search(/\s/);
    const link = end < 0 ? trimmed : trimmed.slice(0, end);
    return safeUrl(link, true) + trimmed.slice(link.length);
  });
  return safe.join(", ");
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

/** Whether a value has nothing that is refused. A name of a function may be written with escapes, as `u\72l(`. */
function isStyle(value: string): boolean {
  const escape = value.indexOf("\\");
  return !NO_STYLE.test(value) && (escape < 0 || !value.includes("(", escape));
}

/** The text of a declaration of a style, or none when its value could end it. A number has pixels as its unit. */
export function declaration(name: string, given: string | number): string {
  const written = name.startsWith("--")
    ? name
    : name.replace(CAPITAL, (letter) => `-${letter.toLowerCase()}`);
  const hasUnit =
    typeof given === "number" && given !== 0 && !written.startsWith("--") && !NO_UNIT.has(written);
  const value = hasUnit ? `${given}px` : String(given);
  if (value === "" || !isStyle(value) || NO_STYLE.test(written) || written.includes(":")) {
    return "";
  }
  return `${written}:${value};`;
}
