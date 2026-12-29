// The `data:` URLs of the Fetch standard (021 FR-002).
import { Uint8Array } from "../lang/typed_arrays.ts";
import { atob } from "./base64.ts";
import { isToken } from "./headers.ts";

const DEFAULT_TYPE = "text/plain;charset=US-ASCII";
const PERCENT = 0x25;

/** What a `data:` URL has. */
export interface DataContent {
  readonly type: string;
  readonly bytes: Uint8Array;
}

function trimmed(text: string): string {
  return text.replace(/^[\t\n\r ]+|[\t\n\r ]+$/g, "");
}

/** The value of a parameter written between quotes. */
function unquoted(text: string): string {
  const end = /^"(?:[^"\\]|\\[^])*/.exec(text)?.[0] ?? "\"";
  return end.slice(1).replace(/\\([^])/g, "$1");
}

/** The parts of `text` between semicolons, without those inside quotes. */
function partsOf(text: string): string[] {
  return text.match(/(?:[^;"]|"(?:[^"\\]|\\[^])*(?:"|$))+/g) ?? [];
}

/** The type that `text` names, in the form of the MIME Sniffing standard; nothing if it names none. */
export function mimeType(text: string): string | undefined {
  const [essence = "", ...rest] = partsOf(trimmed(text));
  const slash = essence.indexOf("/");
  const type = essence.slice(0, Math.max(slash, 0));
  const subtype = trimmed(essence.slice(slash + 1));
  if (!isToken(type) || !isToken(subtype)) {
    return undefined;
  }
  const values = new Map<string, string>();
  for (const part of rest) {
    const equals = part.indexOf("=");
    const name = trimmed(part.slice(0, Math.max(equals, 0))).toLowerCase();
    const given = part.slice(equals + 1);
    const value = given.startsWith("\"") ? unquoted(given) : trimmed(given);
    const isGiven = given.startsWith("\"") || value !== "";
    if (isGiven && isToken(name) && !values.has(name) && /^[\t\x20-\x7e\x80-\xff]*$/.test(value)) {
      values.set(name, value);
    }
  }
  let whole = `${type}/${subtype}`.toLowerCase();
  for (const [name, value] of values) {
    whole += `;${name}=${isToken(value) ? value : `"${value.replace(/["\\]/g, "\\$&")}"`}`;
  }
  return whole;
}

/** The value of a hexadecimal digit, or -1. */
function digitOf(code: number): number {
  if (code >= 0x30 && code <= 0x39) {
    return code - 0x30;
  }
  const letter = code | 0x20;
  return letter >= 0x61 && letter <= 0x66 ? letter - 0x57 : -1;
}

/** The bytes of `text`, a part of a URL, whose characters are of ASCII. */
function percentDecoded(text: string): Uint8Array {
  const bytes: number[] = [];
  for (let place = 0; place < text.length; place += 1) {
    let byte = text.charCodeAt(place);
    if (byte === PERCENT && place + 2 < text.length) {
      const high = digitOf(text.charCodeAt(place + 1));
      const low = digitOf(text.charCodeAt(place + 2));
      if (high >= 0 && low >= 0) {
        byte = high * 16 + low;
        place += 2;
      }
    }
    bytes.push(byte);
  }
  return new Uint8Array(bytes);
}

function binaryOf(bytes: Uint8Array): string {
  const parts: string[] = [];
  for (const byte of bytes) {
    parts.push(String.fromCharCode(byte));
  }
  return parts.join("");
}

function bytesOfBinary(text: string): Uint8Array {
  const bytes: number[] = [];
  for (let place = 0; place < text.length; place += 1) {
    bytes.push(text.charCodeAt(place));
  }
  return new Uint8Array(bytes);
}

/** What the `data:` URL `href`, without its fragment, has. Throws a `TypeError` for one that is malformed. */
export function dataContent(href: string): DataContent {
  const comma = href.indexOf(",");
  if (comma < 0) {
    throw new TypeError("The data: URL has no comma");
  }
  let type = trimmed(href.slice("data:".length, comma));
  let bytes = percentDecoded(href.slice(comma + 1));
  const mark = /; *base64$/i.exec(type);
  if (mark !== null) {
    type = type.slice(0, mark.index);
    try {
      bytes = bytesOfBinary(atob(binaryOf(bytes)));
    } catch (error) {
      const options = error instanceof Error ? { cause: error } : {};
      throw new TypeError("The data: URL is not correctly encoded in base64", options);
    }
  }
  return {
    type: mimeType(type.startsWith(";") ? `text/plain${type}` : type) ?? DEFAULT_TYPE,
    bytes,
  };
}
