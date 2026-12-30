// The text of a `<script type="application/ld+json">` (068 FR-006).

/** What could end the script or start a comment in it, and the ends of line that only JSON has in a text. */
const SENSITIVE = /[<>&\u2028\u2029]/g;

function escaped(character: string): string {
  return `\\u${character.charCodeAt(0).toString(16).padStart(4, "0")}`;
}

/** `data` as JSON that a script of a page can have inside: these characters are only in the texts of JSON. */
export function jsonLdText<T>(data: T): string {
  const text: string | undefined = JSON.stringify(data);
  if (text === undefined) {
    throw new TypeError("The value has no form in JSON");
  }
  return text.replace(SENSITIVE, escaped);
}
