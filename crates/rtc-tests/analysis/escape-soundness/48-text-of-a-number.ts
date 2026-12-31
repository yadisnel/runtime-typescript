// `String` runs the `toString` of an object, which may throw what the module keeps. The text of a number runs no method, so
// what is beside an error of its call stays in the request, and what is beside one of the text of an object does not.
const failures: Failure[] = [];
let last = "";

class Failure extends Error {
  readonly names: string[] = [];
}

class Loud {
  toString(): string {
    const failure = new Failure("loud");
    failures.push(failure);
    throw failure;
  }
}

function ofNumber(n: number): number {
  const beside: unknown[] = [["a"]];
  try {
    return String(n).length + String(4).length;
  } catch (error) {
    beside.push(error);
    return beside.length;
  }
}

function ofObject(loud: Loud): number {
  const beside: unknown[] = [["b"]];
  try {
    return String(loud).length;
  } catch (error) {
    beside.push(error);
    return beside.length;
  }
}

function sizeOf(value: bigint | string[]): number {
  return typeof value === "bigint" ? String(value).length : value.length;
}

function keep(word: string): void {
  // The text of a string is the same string.
  last = String(`${word}!`);
}

// The server calls it for each request.
export function fetch(): number {
  keep("c");
  return ofNumber(3) + ofObject(new Loud()) + sizeOf(4n) + sizeOf(["d"]) + last.length;
}
