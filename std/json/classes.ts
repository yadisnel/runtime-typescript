// The classes whose objects a text of JSON has as a string (028 FR-007). The module of each class says how it is read, so a
// program that uses none does not have them.

const readers = new Map<string, (text: string) => object>();

/** Reads the objects of the class `name` with `read`, which throws a `SyntaxError` or a `RangeError` for a wrong text. */
export function readAsText(name: string, read: (text: string) => object): void {
  readers.set(name, read);
}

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
