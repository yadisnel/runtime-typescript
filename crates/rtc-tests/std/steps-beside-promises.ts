// The iterator of a list is asked for its next step beside objects whose `next` gives a promise, a text or nothing
// that is a step. None of them is that iterator, and each call gives what its own object gives.
interface Arrival {
  next(): Promise<string>;
}
interface Either {
  next(): Promise<string> | string;
}
interface Quiet {
  next(): void;
}
interface Maybe {
  next?: () => Promise<number>;
}
class Queue implements Arrival {
  constructor(private readonly text: string) {}
  async next(): Promise<string> {
    return this.text;
  }
}
class Mixed implements Either {
  next(): Promise<string> | string {
    return "mixed";
  }
}
const calls: string[] = [];

async function arrived(arrival: Arrival): Promise<string> {
  return await arrival.next();
}

async function either(one: Either): Promise<string> {
  return await one.next();
}

function quiet(one: Quiet): string {
  one.next();
  return calls.join("");
}

async function maybe(one: Maybe): Promise<string> {
  return String(await one.next?.());
}

function* counted(): Generator<number> {
  yield 1;
  yield 2;
}

async function* later(): AsyncGenerator<string> {
  yield "later";
}

function total(values: Iterable<number>): number {
  let sum = 0;
  for (const value of values) {
    sum += value;
  }
  return sum;
}

function stepped(): Iterator<number> {
  let at = 0;
  return { next: () => (at < 3 ? { done: false, value: (at += 1) } : { done: true, value: undefined }) };
}

async function first(steps: AsyncIterator<string>): Promise<string> {
  const step = await steps.next();
  return step.done === true ? "done" : step.value;
}

export async function run(): Promise<string> {
  const kept = new Map<string, number>([["a", 1], ["b", 2]]);
  const lines = [
    String(kept.size),
    await arrived({ next: async () => "literal" }),
    await arrived({
      async next(): Promise<string> {
        return "method";
      },
    }),
    await arrived(new Queue("class")),
    await either({ next: () => "text" }),
    await either({ next: async () => "promise" }),
    await either(new Mixed()),
    quiet({ next: () => void calls.push("quiet") }),
    await maybe({ next: async () => 7 }),
    await maybe({}),
    await first(later()),
    await first({ next: async () => ({ done: false, value: "async" }) }),
    String(total(counted())),
    String(total(new Set([3, 4]))),
    String(total({ [Symbol.iterator]: stepped })),
    [...kept.keys()].join(""),
  ];
  return lines.join(" ");
}
