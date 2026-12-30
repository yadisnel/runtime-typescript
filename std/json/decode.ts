// The parsing of a text as a type: the compiler makes the decoder, and here are its errors.

import type { Bytes } from "rt:bytes";

import { elementAt } from "../lang/native.ts";
import { decimal } from "../num/decimal.ts";
import { refine } from "../web/validation_custom.ts";
import { errorOf, type ValidationError } from "../web/validation_errors.ts";
import { objectOf } from "./classes.ts";
import {
  decoded,
  decodedAs,
  jsonReadEnd,
  jsonReadOpen,
  jsonReadPaths,
  jsonReadUnique,
} from "./native.ts";

/** How many texts a decoder notes for each problem. The first one is its place. */
const PARTS = 5;

/** The names that the fields of an object have in the text, for `decodedAs`. */
export interface Fields {
  readonly names: string;
  /** Whether another field is a problem. */
  readonly isStrict: boolean;
  /** The JSON pointer that each field has in the text, by the one that it has in the type. */
  readonly pointers: ReadonlyMap<string, string>;
}

/** The text of `source`, which is UTF-8 when it comes as bytes. */
export function textOf(source: string | Bytes): string {
  if (typeof source === "string") {
    return source;
  }
  try {
    return source.toText(true);
  } catch {
    throw notUtf8();
  }
}

export function notUtf8(): SyntaxError {
  const error = new SyntaxError("The bytes of the JSON text are not UTF-8");
  error.code = "ERR_JSON_UTF8";
  return error;
}

function decimalOf(text: string): decimal {
  return decimal.from(text);
}

/** The `T` that `text` writes. */
export function parsed<T>(text: string, fields: Fields | undefined): T {
  const reader: i64[] = [];
  const parts: string[] = [];
  jsonReadOpen(text, reader);
  const value = fields === undefined
    ? decoded<T>(text, reader, parts, refine, decimalOf, objectOf)
    : decodedAs<T>(text, reader, parts, refine, decimalOf, objectOf, fields.names, fields.isStrict);
  jsonReadEnd(text, reader);
  if (parts.length === 0) {
    return value;
  }
  // The last value of a repeated key is the one that counts, and a problem may be in another.
  const unique = jsonReadUnique(text, reader);
  if (unique !== text) {
    return parsed<T>(unique, fields);
  }
  throw problems(text, reader, parts, fields?.pointers);
}

/** The error with the problems of `parts`, once their places are paths. */
function problems(
  text: string,
  reader: i64[],
  parts: string[],
  pointers: ReadonlyMap<string, string> | undefined,
): ValidationError {
  const places = parts.filter((_, index) => index % PARTS === 0);
  const paths = jsonReadPaths(text, reader, places);
  return errorOf(parts.map((part, index) => {
      if (index % PARTS !== 0) {
        return part;
      }
      const path = elementAt(paths, index / PARTS);
      // A field that is missing has the name of the type: the text does not have it.
      return parts[index + 1] === "required" ? pointers?.get(path) ?? path : path;
    }));
}
