// `using` and `await using`: when each resource is disposed, in which order, and what an error leaves.
const log: string[] = [];

class Resource {
  constructor(readonly name: string, readonly fails: boolean = false) {
    log.push(`+${name}`);
  }
  [Symbol.dispose](): void {
    log.push(`-${this.name}`);
    if (this.fails) {
      throw new Error(`dispose ${this.name}`);
    }
  }
}

class Slow {
  constructor(readonly name: string, readonly fails: boolean = false) {}
  async [Symbol.asyncDispose](): Promise<void> {
    log.push(`<${this.name}`);
    await null;
    log.push(`${this.name}>`);
    if (this.fails) {
      throw new Error(`slow ${this.name}`);
    }
  }
}

// A loop of the module that disposes of each step makes the module wait.
let first = "";
for (await using slow of [new Slow("t"), new Slow("u")]) {
  first += slow.name;
}
const top = `${first} ${log.join(" ")}`;

function told(run: () => string): string {
  log.length = 0;
  let out = "";
  try {
    out = run();
  } catch (error) {
    out = shown(error);
  }
  return `${log.join(" ")} = ${out}`;
}

function shown(error: unknown): string {
  if (error instanceof SuppressedError) {
    return `${error.name}(${shown(error.error)}, ${shown(error.suppressed)})`;
  }
  return error instanceof Error ? error.message : "?";
}

function inOrder(): string {
  using a = new Resource("a"), b = new Resource("b");
  {
    using c = new Resource("c");
    log.push(c.name);
  }
  log.push("end");
  return a.name + b.name;
}

function maybe(there: boolean): string {
  using none = null;
  using some = there ? new Resource("some") : undefined;
  return `${none} ${some?.name}`;
}

function failing(body: boolean): string {
  using a = new Resource("a", true);
  using b = new Resource("b", true);
  if (body) {
    throw new Error("body");
  }
  return a.name + b.name;
}

function looped(): string {
  let seen = "";
  outer: for (let round = 0; round < 2; round++) {
    for (using item of [new Resource("x"), new Resource("y"), new Resource("z")]) {
      if (item.name === "x") {
        continue;
      }
      seen += item.name;
      if (round === 0) {
        break;
      }
      break outer;
    }
  }
  return seen;
}

function literal(): string {
  const last = { [Symbol.dispose]: () => { log.push("first"); } };
  using held = last;
  const read = () => held === last;
  last[Symbol.dispose] = () => { log.push("second"); };
  return String(read());
}

async function waited(fails: boolean): Promise<string> {
  await using a = new Slow("a", fails);
  using b = new Resource("b");
  await using c = new Slow("c", fails);
  await using d = new Resource("d");
  await using none = null;
  log.push("body");
  return a.name + b.name + c.name + d.name + String(none);
}

async function ticks(run: () => Promise<void>): Promise<string> {
  let done = false;
  let count = 0;
  const ended = run().then(() => { done = true; });
  while (!done) {
    count++;
    await null;
  }
  await ended;
  return String(count);
}

async function empty(): Promise<void> {
  await using a = null;
  await using b = undefined;
  void a;
  void b;
}

// The getter runs when the variable is declared, once.
function read(): string {
  const held = {
    get [Symbol.dispose](): () => void {
      log.push("get");
      return () => { log.push("call"); };
    },
  };
  {
    using one = held;
    log.push(String(one === held));
  }
  return "read";
}

// A disposal that throws before it gives a promise does not count as a wait.
async function early(): Promise<void> {
  const thrower = {
    [Symbol.asyncDispose]: (): Promise<void> => { throw new Error("early"); },
  };
  try {
    await using a = thrower;
    await using b = null;
    void a;
    void b;
  } catch (error) {
    log.push(shown(error));
  }
}

async function late(): Promise<void> {
  try {
    await using a = new Resource("late", true);
    void a;
  } catch (error) {
    log.push(shown(error));
  }
}

// Each block has its waits.
async function nested(): Promise<void> {
  await using a = null;
  {
    await using b = null;
    void b;
  }
  void a;
}

async function mixed(): Promise<void> {
  await using a = null;
  using b = new Resource("b");
  await using c = null;
  void a;
  void b;
  void c;
}

async function settled(run: () => Promise<string>): Promise<string> {
  log.length = 0;
  let out = "";
  try {
    out = await run();
  } catch (error) {
    out = shown(error);
  }
  return `${log.join(" ")} = ${out}`;
}

export async function run(): Promise<string> {
  const lines = [top, told(inOrder), told(() => maybe(true)), told(() => maybe(false)), told(() => failing(false))];
  lines.push(told(() => failing(true)), told(looped), told(literal));
  lines.push(await settled(() => waited(false)), await settled(() => waited(true)));
  lines.push(await ticks(empty), await ticks(mixed), await ticks(nested));
  lines.push(told(read), await ticks(early), await ticks(late), log.join(" "));
  return lines.join("\n");
}
