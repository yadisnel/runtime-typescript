// An object that holds functions of several types calls each one with its own: the error that the module keeps goes to
// `fallback` and not to `children`, so what is given to those stays in the request. What `fallback` keeps does not.
class Output {
  #parts: string[] = [];
  put(part: string): void {
    this.#parts.push(part);
  }
  get size(): number {
    return this.#parts.length;
  }
}

class Failure extends Error {}

interface Boundary {
  children: (output: Output) => void;
  fallback: (error: Failure) => string[];
}

const failures: Failure[] = [];
let shown: string[] = [];

function run(boundary: Boundary, output: Output): number {
  try {
    boundary.children(output);
  } catch (error) {
    if (error instanceof Failure) {
      failures.push(error);
      return boundary.fallback(error).length;
    }
  }
  return output.size;
}

function inTheRequest(): number {
  const words = ["a"];
  return run({ children: (output) => output.put(words[0] ?? ""), fallback: () => ["b"] }, new Output());
}

function keptByFallback(): number {
  const lines = ["c"];
  const boundary: Boundary = {
    children: () => {
      throw new Failure("bad");
    },
    fallback: () => {
      shown = lines;
      return lines;
    },
  };
  return run(boundary, new Output());
}

// The server calls it for each request.
export function fetch(): number {
  return inTheRequest() + keptByFallback() + shown.length;
}
