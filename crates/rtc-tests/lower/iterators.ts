// `for…of`, spreads and array patterns over objects with an iterator, which is closed when something stops before its end.
let log = "";

class Range {
  constructor(
    readonly from: number,
    readonly to: number,
  ) {}
  [Symbol.iterator](): Steps {
    log += `open ${this.from} `;
    return new Steps(this.from, this.to);
  }
}

class Steps {
  constructor(
    private at: number,
    private readonly to: number,
  ) {}
  next(): { done: boolean; value: number } {
    this.at += 1;
    return { done: this.at > this.to, value: this.at - 1 };
  }
  return(): { done: boolean; value: number } {
    log += "closed ";
    return { done: true, value: 0 };
  }
}

// An iterator without `return`, whose last step has no value.
class Words implements Iterable<string> {
  constructor(private readonly words: string[]) {}
  [Symbol.iterator](): Iterator<string> {
    const words = this.words;
    let at = 0;
    return {
      next(): IteratorResult<string> {
        const word = words[at];
        at += 1;
        return word === undefined ? { done: true, value: undefined } : { done: false, value: word };
      },
    };
  }
}

class Failing {
  [Symbol.iterator](): Failing {
    return this;
  }
  next(): { done?: boolean; value: string } {
    throw new Error("next failed");
  }
  return(): { done?: boolean; value: string } {
    log += "never ";
    return { value: "" };
  }
}

class BadClose {
  [Symbol.iterator](): BadClose {
    return this;
  }
  next(): { value: number } {
    return { value: 7 };
  }
  return(): { value: number } {
    throw new Error("return failed");
  }
}

function first(range: Range): number {
  for (const n of range) return n;
  return -1;
}

function sum(range: Iterable<number> | Range): number {
  let total = 0;
  for (const n of range) total += n;
  return total;
}

function jumps(): string {
  let out = "";
  outer: for (const a of new Range(0, 5)) {
    for (const b of new Range(0, 5)) {
      if (b > a) continue outer;
      if (a === 2) break outer;
      if (b === 1) continue;
      out += `${a}${b} `;
    }
    out += "| ";
  }
  return out;
}

function message(run: () => void): string {
  try {
    run();
    return "nothing";
  } catch (error) {
    return error instanceof Error ? error.message : "?";
  }
}

function taken(): string {
  const text = log;
  log = "";
  return text;
}

function tail(...rest: number[]): string {
  return `${rest.length}:${rest.join()}`;
}

function patterns(): string {
  const [a, , b = 9, ...rest] = new Range(1, 6);
  const [c] = new Range(1, 6);
  const [d, e = 5] = new Range(1, 2);
  let f: number | undefined = 0;
  let g = "";
  [f] = new Range(3, 3);
  [g = "none"] = new Words(["w", "x"]);
  return `${a} ${b} ${rest.join()} ${c} ${d} ${e} ${f} ${g}`;
}

export function run(): string {
  let out = `${sum(new Range(1, 4))} ${taken()}\n`;
  out += `${first(new Range(3, 9))} ${taken()}${first(new Range(3, 3))} ${taken()}\n`;
  out += `${jumps()}${taken()}\n`;
  for (const word of new Words(["a", "b"])) out += word;
  out += [..."xy", ...new Words(["c"]), "d"].join();
  out += ` ${tail(0, ...new Range(5, 7))} ${taken()}\n`;
  out += `${patterns()} ${taken()}\n`;
  const thrown = message(() => {
    for (const n of new Range(0, 2)) throw new Error(`body ${n}`);
  });
  const next = message(() => {
    for (const text of new Failing()) log += text;
  });
  const both = message(() => {
    for (const n of new BadClose()) throw new Error(`first ${n}`);
  });
  const close = message(() => {
    for (const n of new BadClose()) if (n === 7) break;
  });
  const pattern = message(() => {
    const [text] = new Failing();
    log += text;
  });
  out += `${thrown}, ${next}, ${both}, ${close}, ${pattern} ${taken()}\n`;
  const pair: [number, string] = [1, "two"];
  for (const part of pair) out += `${part} `;
  const wide: (number | string)[] = [0, ...pair];
  wide.push(...wide, ...new Range(8, 9));
  return `${out}${wide.join()} ${taken()}`;
}
