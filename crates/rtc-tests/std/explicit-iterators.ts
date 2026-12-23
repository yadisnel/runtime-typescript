// `[Symbol.iterator]()` written in the program, over lists and over an `Iterable` that may be one.
class Twice implements Iterable<number> {
  [Symbol.iterator](): Iterator<number> {
    let left = 2;
    return {
      next: () => {
        left -= 1;
        return left >= 0 ? { done: false, value: left } : { done: true, value: undefined };
      },
    };
  }
}

/** Its iterator has a member that the one of an `Iterable` does not. */
class Steps {
  readonly left = 3;

  [Symbol.iterator](): StepIterator {
    return new StepIterator(this.left);
  }
}

class StepIterator implements Iterator<number> {
  constructor(public left: number) {}

  next(): IteratorResult<number> {
    this.left -= 1;
    return this.left < 0 ? { done: true, value: undefined } : { done: false, value: this.left };
  }
}

function maybe(values?: Iterable<string>): string {
  const step = values?.[Symbol.iterator]().next();
  return step === undefined ? "nothing" : String(step.value);
}

function either(values: number[] | string): string {
  const iterator = values[Symbol.iterator]();
  iterator.next();
  return String(iterator.next().value);
}

function first<T>(values: Iterable<T>): T | undefined {
  const step = values[Symbol.iterator]().next();
  return step.done === true ? undefined : step.value;
}

function joined<T>(values: Iterable<T>): string {
  const iterator = values[Symbol.iterator]();
  let out = "";
  for (let step = iterator.next(); step.done !== true; step = iterator.next()) {
    out += `<${String(step.value)}>`;
  }
  return out;
}

export function run(): string {
  const lines: string[] = [joined([1, 2, 3]), joined("añ😀"), joined(new Set(["a", "b"])), joined(new Twice())];
  lines.push(String(first([7, 8])), String(first<number>([])), String(first("xy")));
  const pair: [string, number] = ["p", 1];
  lines.push(joined<string | number>(pair));
  const own = [4, 5][Symbol.iterator]();
  own.next();
  lines.push(String(own.next().value), String(own.next().done));
  const letters = "hé"[Symbol.iterator]();
  lines.push(String(letters.next().value), [...letters].join());
  const entry = new Map([["k", 1]])[Symbol.iterator]().next();
  lines.push(entry.done === true ? "none" : entry.value[0]);
  const steps = new Steps()[Symbol.iterator]();
  steps.next();
  lines.push(String(steps.left), joined(new Steps()));
  lines.push(maybe(), maybe(["one"]), either([1, 2]), either("ab"));
  const grown = [1];
  const growing = (grown as Iterable<number>)[Symbol.iterator]();
  growing.next();
  grown.push(2);
  lines.push(String(growing.next().value), String(growing.next().done));
  grown.push(3);
  lines.push(String(growing.next().done));
  lines.push([1, 2, 3][Symbol.iterator]().map((n) => n * 2).toArray().join());
  return lines.join(" | ");
}
