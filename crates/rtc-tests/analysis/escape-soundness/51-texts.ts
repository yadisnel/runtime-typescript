// A text that an error holds is no function, also when nothing is known of what throws the error: what goes to the code
// that shows either stays in the request. A function that an error holds may be any one, so what it gets is on the
// heap.
class Output {
  #parts: string[] = [];
  put(part: string): void {
    this.#parts.push(part);
  }
  get size(): number {
    return this.#parts.length;
  }
}

type Shown = string | ((output: Output) => void);

class Failure extends Error {
  readonly shown: Shown;
  constructor(shown: Shown) {
    super("bad");
    this.shown = shown;
  }
}

let last: Output | undefined;
let hook: () => void = () => {
  throw new Failure((output) => {
    last = output;
  });
};

export function use(other: () => void): void {
  hook = other;
}

function show(shown: Shown, output: Output): number {
  if (typeof shown === "string") {
    output.put(shown);
  } else {
    shown(output);
  }
  return output.size;
}

function textOf(output: Output): number {
  try {
    hook();
  } catch (error) {
    return show(error instanceof Error ? error.message : "", output);
  }
  return 0;
}

function functionOf(output: Output): number {
  try {
    hook();
  } catch (error) {
    return show(error instanceof Failure ? error.shown : "", output);
  }
  return 0;
}

// The server calls it for each request.
export function fetch(): number {
  const inTheRequest = new Output();
  const kept = new Output();
  return textOf(inTheRequest) + functionOf(kept) + (last?.size ?? 0);
}
