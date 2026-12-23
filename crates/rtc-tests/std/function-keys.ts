// Functions compared and as keys: a function is itself, whatever the type it is seen through.
const lines: string[] = [];

function note(...values: (string | number | boolean | undefined)[]): void {
  lines.push(values.map((value) => `${value}`).join(" "));
}

type Listener = (event: string) => void;

const calls: string[] = [];
const first: Listener = (event) => {
  calls.push(`first ${event}`);
};
function second(event: string): void {
  calls.push(`second ${event}`);
}
// It takes no argument, so as a `Listener` it is adapted.
function third(): void {
  calls.push("third");
}

const listeners = new Set<Listener>();
listeners.add(first).add(second).add(third).add(first).add(second).add(third);
note(listeners.size, listeners.has(third), listeners.has(second));
listeners.delete(third);
note(listeners.size, listeners.has(third));
for (const listener of listeners) {
  listener("a");
}
note(calls.join());

const seen: Listener = third;
const again: Listener = seen;
note(seen === third, again === seen, first === seen, first === first);

const make = (count: number): (() => number) => () => count;
const [one, other] = [make(1), make(1)];
note(one === other, one === one);

const names = new Map<unknown, string>();
names.set(first, "first").set(make, "make").set("first", "text");
note(names.get(first), names.get(make), names.get("first"), names.get(second));

class Counter {
  static zero(): number {
    return 0;
  }
  next(): number {
    return 1;
  }
}
const [a, b] = [new Counter(), new Counter()];
note(a.next === b.next, Counter.zero === Counter.zero);
const maybe: (() => number) | undefined = calls.length > 0 ? a.next : undefined;
note(maybe === undefined, maybe === b.next, maybe === Counter.zero);

// Seen as a map of unknown keys, it takes no new function: nothing says how to call one.
const counts = new Map<Listener, number>([[first, 1]]);
const open: Map<unknown, number> = counts;
note(open.get(first), open.has(second), counts.size);

export function run(): string {
  return lines.join("\n");
}
