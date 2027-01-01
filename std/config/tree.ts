// The parts of a JSON text that starts at its first sign. The names of the settings are of the application, so no type of this
// module has them, and their values stay in JSON.

import { validate } from "rt:validate";

/** The texts between the commas of an array or of an object. */
export function partsOf(json: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let isText = false;
  let start = 1;
  for (let at = 1; at < json.length - 1; at += 1) {
    const char = json[at];
    if (isText) {
      if (char === "\\") {
        at += 1;
      } else if (char === '"') {
        isText = false;
      }
    } else if (char === '"') {
      isText = true;
    } else if (char === "{" || char === "[") {
      depth += 1;
    } else if (char === "}" || char === "]") {
      depth -= 1;
    } else if (char === "," && depth === 0) {
      parts.push(json.slice(start, at).trim());
      start = at + 1;
    }
  }
  const last = json.slice(start, -1).trim();
  if (last !== "") {
    parts.push(last);
  }
  return parts;
}

/** Whether a JSON text is an object. */
export function isObject(json: string): boolean {
  return json.startsWith("{");
}

/** Where the text at the start of `json` ends. */
function endOfText(json: string): number {
  let at = 1;
  while (at < json.length && json[at] !== '"') {
    at += json[at] === "\\" ? 2 : 1;
  }
  return at + 1;
}

/** The JSON of each field of an object, by its name; none for another value. */
export function fieldsOf(json: string): Map<string, string> {
  if (!isObject(json)) {
    return new Map();
  }
  return new Map(partsOf(json).map((part): [string, string] => {
    const end = endOfText(part);
    return [textOf(part.slice(0, end)), part.slice(part.indexOf(":", end) + 1).trimStart()];
  }));
}

/** The text of a JSON string. */
export function textOf(json: string): string {
  return validate<string>(JSON.parse(json));
}
