// The fields of a CSV text from the values of a program.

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
    (!trim || text === text.trim());
  return isPlain ? text : `${quote}${text.replaceAll(quote, quote + quote)}${quote}`;
}

function noField(name: string): TypeError {
  const error = new TypeError(`The value of "${name}" has no text in CSV`);
  error.code = "ERR_CSV_VALUE";
  return error;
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
