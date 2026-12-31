// The classes whose objects a text of JSON has as a string. The module of each class says how it is read, so a
// program that uses none does not have them.

const readers = new Map<string, (text: string) => object>();

/** Reads the objects of the class `name` with `read`, which throws a `SyntaxError` or a `RangeError` for a wrong text. */
export function readAsText(name: string, read: (text: string) => object): void {
  readers.set(name, read);
}

/** The instant of `text`: the one that `toJSON` of a `Date` writes, also with an offset or without thousandths. */
function dateOf(text: string): Date {
  const time = text.indexOf("T");
  const sign = text.charAt(text.length - 6);
  // A year of four digits, or of six with its sign, and a time that says its offset.
  const isWhole =
    (time === 10 || time === 13) && (text.endsWith("Z") || sign === "+" || sign === "-");
  const date = new Date(text);
  if (!isWhole || Number.isNaN(date.getTime())) {
    throw new RangeError("The text is not an instant");
  }
  return date;
}

readAsText("Date", dateOf);

/** The object of the class `name` that `text` writes, or `undefined` when it writes none. */
export function objectOf(name: string, text: string): unknown {
  const read = readers.get(name);
  if (read === undefined) {
    throw new Error(`No module says how to read a \`${name}\``);
  }
  try {
    return read(text);
  } catch (error) {
    if (error instanceof SyntaxError || error instanceof RangeError) {
      return undefined;
    }
    throw error;
  }
}
