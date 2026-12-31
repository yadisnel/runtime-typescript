// What a closure keeps of the result of a function that it captures is on the heap, whoever calls the closure: code that is
// not known, the function that makes it or one that gets it. What a captured function throws or gives to a promise does not
// take there what the function itself holds.
interface Item {
  n: number;
}

const kept: Item[] = [];
let hook: () => void = () => {};

function keepLater(make: () => Item): void {
  hook = () => {
    kept.push(make());
  };
}

function keepNow(make: () => Item): void {
  const keep = (): void => {
    kept.push(make());
  };
  keep();
}

function keeper(make: () => Item): () => void {
  return () => {
    kept.push(make());
  };
}

class Refused extends Error {}

function guarded(content: () => number, fallback: (error: Error) => number): () => number {
  const shown = (error: Error): number => {
    if (error instanceof Refused) {
      throw error;
    }
    return fallback(error);
  };
  return () => {
    try {
      return content();
    } catch (error) {
      return shown(error instanceof Error ? error : new Refused("no error"));
    }
  };
}

function keptByAClosure(): void {
  const first = { n: 1 };
  keepLater(() => first);
  hook();
  const second = { n: 2 };
  keepNow(() => second);
  const third = { n: 3 };
  keeper(() => third)();
}

function inTheRequest(): number {
  const fourth = { n: 4 };
  const content = (): number => {
    if (fourth.n > 4) {
      throw new Refused("many");
    }
    return fourth.n;
  };
  return guarded(content, (error) => fourth.n + error.message.length)();
}

// The server calls it for each request.
export async function fetch(): Promise<number> {
  keptByAClosure();
  return inTheRequest() + kept.length;
}
