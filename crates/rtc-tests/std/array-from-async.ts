const lines: string[] = [];
function note(...parts: readonly unknown[]): void {
  lines.push(parts.map((part) => `${part}`).join(" "));
}

/** An asynchronous iterator that tells what is asked of it. */
class Slow {
  private at = 0;

  constructor(private readonly name: string, private readonly values: readonly number[]) {}

  async next(): Promise<IteratorResult<number, undefined>> {
    note(this.name, "next");
    const at = this.at;
    this.at += 1;
    if (at >= this.values.length) {
      return { done: true, value: undefined };
    }
    return { done: false, value: this.values[at] ?? 0 };
  }

  async return(): Promise<IteratorResult<number, undefined>> {
    note(this.name, "return");
    return { done: true, value: undefined };
  }

  [Symbol.asyncIterator](): AsyncIterator<number, undefined> {
    return this;
  }
}

async function ticks(name: string, count: number): Promise<void> {
  for (let tick = 0; tick < count; tick += 1) {
    await undefined;
    note(name, tick);
  }
}

async function attempt(work: () => Promise<unknown>): Promise<void> {
  try {
    note("gave", await work());
  } catch (error) {
    note(error instanceof Error ? `${error.name} ${error.message}` : "?");
  }
}

async function told<T>(name: string, made: Promise<T>): Promise<void> {
  const value = await made;
  note(name, value);
}

export async function run(): Promise<string> {
  note(await Array.fromAsync([1, 2, 3]));
  note(await Array.fromAsync([Promise.resolve("a"), "b"]));
  note(await Array.fromAsync(new Set([1, 2]), (value, index) => value + index));
  note(await Array.fromAsync([1, 2], async (value) => value * 2));
  note(await Array.fromAsync({ length: 2 }, (_, index) => index * 3));
  note(await Array.fromAsync("añ𝄞"));
  note(await Array.fromAsync(new Slow("slow", [5, 6])));
  note(await Array.fromAsync(new Slow("mapped", [5, 6]), (value, index) => `${index}:${value}`));
  await attempt(() => Array.fromAsync(new Slow("thrown", [5, 6]), (): number => {
    throw new RangeError("no");
  }));
  await attempt(() => Array.fromAsync([1, Promise.reject(new Error("rejected"))]));
  await Promise.all([told("list", Array.fromAsync([1, 2])), ticks("list", 8)]);
  await Promise.all([told("async", Array.fromAsync(new Slow("order", [1]))), ticks("async", 8)]);
  await Promise.all([told("change", Array.fromAsync([1], (value) => value)), ticks("change", 8)]);
  await Promise.all([told("length", Array.fromAsync({ length: 1 }, () => 1)), ticks("length", 8)]);
  return lines.join("\n");
}
