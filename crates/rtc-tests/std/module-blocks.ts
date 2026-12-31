// The variables of the blocks at the top of a module, which the functions made there read and change.
const seen: string[] = [];

{
  let calls = 0;
  [1, 2].forEach(() => {
    calls++;
  });
  seen.push(`calls ${calls}`);
}

{
  let calls = "none";
  const note = (text: string): void => {
    calls = text;
  };
  note("one");
  seen.push(calls);
}

const kept: (() => number)[] = [];
for (const step of [1, 10]) {
  let total = 0;
  const own = { times: 0 };
  kept.push(() => {
    total += step;
    own.times++;
    return total + own.times;
  });
}

if (seen.length === 2) {
  let last: { text: string } | undefined;
  for (const text of ["a", "b"]) {
    const set = (): void => {
      last = { text };
    };
    set();
  }
  seen.push(last === undefined ? "nothing" : "something");
}

try {
  let before = 1;
  const fail = (): never => {
    before = 2;
    throw new Error("failed");
  };
  try {
    fail();
  } finally {
    seen.push(`before ${before}`);
  }
} catch (error) {
  seen.push(error instanceof Error ? error.message : "unknown");
}

{
  class Counter {
    static made = 0;
    readonly id: number;
    constructor() {
      Counter.made++;
      this.id = Counter.made;
    }
  }
  let sum = 0;
  const add = (): void => {
    sum += new Counter().id;
  };
  add();
  add();
  seen.push(`sum ${sum}`);
}

export function run(): string {
  return [...seen, ...kept.map((next) => `${next()} ${next()}`)].join("\n");
}
