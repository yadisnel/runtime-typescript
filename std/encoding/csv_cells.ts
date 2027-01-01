// The fields of a CSV text from the values of a program.

import { unfit } from "./errors.ts";

/** The sign that says the order of the bytes at the start of a text, and is of no field there. */
export const BYTE_ORDER_MARK = 0xfeff;

/** How a text is written. */
export interface Form {
  readonly delimiter: string;
  readonly quote: string;
  readonly trim: boolean;
}

/** `text` as a field, with quotes when it would be read as another without them. */
export function quoted(text: string, { delimiter, quote, trim }: Form): string {
  const isPlain =
    !text.includes(delimiter) &&
    !text.includes(quote) &&
    !text.includes("\n") &&
    !text.includes("\r") &&
    text.charCodeAt(0) !== BYTE_ORDER_MARK &&
    (!trim || text === text.trim());
  return isPlain ? text : `${quote}${text.replaceAll(quote, quote + quote)}${quote}`;
}

function noField(name: string): TypeError {
  return unfit(`The value of "${name}" has no text in CSV`, "ERR_CSV_VALUE");
}

/** The field of a value: nothing for `undefined`, and quotes for an empty text that could be taken for it. */
export function cellOf(name: string, value: unknown, form: Form, isRequired: boolean): string {
  switch (typeof value) {
    case "undefined":
      return "";
    case "string":
      return value === "" && !isRequired ? form.quote + form.quote : quoted(value, form);
    case "boolean":
      return value ? "true" : "false";
    case "number":
      if (Number.isFinite(value)) {
        return quoted(String(value), form);
      }
      throw noField(name);
    default:
      throw noField(name);
  }
}
