// Who asks an iterator, how many times, and when it is closed: `for`-`of`, patterns, spreads and the helpers.

const log: string[] = [];

class Range implements Iterable<number> {
  constructor(private readonly from: number, private readonly to: number) {}

  [Symbol.iterator](): Iterator<number> {
    let next = this.from;
    const { to } = this;
    return {
      next: () => {
        log.push(`next${next}`);
        const value = next;
        next += 1;
        return value < to ? { value, done: false } : { value: undefined, done: true };
      },
      return: () => {
        log.push("return");
        return { value: undefined, done: true };
      },
    };
  }
}

function taken(): string {
  return log.splice(0).join();
}

export function run(): string {
  const lines: string[] = [];
  const range = new Range(0, 3);
  const [first] = range;
  lines.push(`${first} ${taken()}`);
  const [a, b, c, d] = range;
  lines.push(`${a}${b}${c}${d} ${taken()}`);
  const [head, ...tail] = range;
  lines.push(`${head} ${tail.join()} ${taken()}`);
  for (const value of range) {
    if (value === 1) {
      break;
    }
  }
  lines.push(taken());
  try {
    for (const value of range) {
      throw new Error(`at ${value}`);
    }
  } catch (error) {
    lines.push(`${error} ${taken()}`);
  }
  lines.push(`${Math.max(...range)} ${[...range, ...range].length} ${taken()}`);
  const helped = Iterator.from(range).map((x) => x * 2).filter((x) => x > 0);
  lines.push(taken(), helped.take(1).toArray().join(), taken());
  lines.push(String(Iterator.from(new Range(1, 9)).some((x) => x > 2)), taken());
  lines.push(String(Iterator.from(new Range(1, 5)).reduce((x, y) => x * y)), taken());
  lines.push([..."añ😀"].join("|"), [...new Map([["k", 1]]).entries()].join(), [...["x", "y"].entries()].join(";"));
  const steps = ["p", "q"][Symbol.iterator]();
  lines.push([steps.next(), steps.next(), steps.next(), steps.next()].map((s) => `${s.value}${s.done}`).join());
  lines.push(new Map([["z", 1], ["y", 2]]).get("y")?.toString() ?? "none");
  return lines.join("\n");
}

console.log(run());
