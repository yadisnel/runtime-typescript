const log: string[] = [];

class Slow {
  constructor(readonly name: string) {}

  async [Symbol.asyncDispose](): Promise<void> {
    log.push(`(${this.name}`);
    await null;
    log.push(`${this.name})`);
  }
}

class Quick {
  constructor(readonly name: string) {}

  [Symbol.dispose](): void {
    log.push(this.name);
  }
}

class Failing {
  [Symbol.asyncDispose](): Promise<void> {
    return Promise.reject(new Error("disposal"));
  }
}

function pick(slow: boolean): Slow | Quick {
  return slow ? new Slow("picked") : new Quick("quick");
}

async function ticks(count: number): Promise<void> {
  for (let i = 0; i < count; i++) {
    await null;
    log.push(`t${i}`);
  }
}

async function both(): Promise<string> {
  await using slow = new Slow("slow");
  using quick = new Quick("plain");
  await using picked = pick(true);
  await using other = pick(false);
  await Promise.resolve();
  return [slow.name, quick.name, picked.name, other.name].join();
}

async function nothing(value: Slow | null): Promise<string> {
  {
    await using held = value;
    log.push(held === null ? "null" : held.name);
  }
  log.push("after");
  return "nothing";
}

async function thrown(): Promise<string> {
  try {
    await using held = new Failing();
    throw new Error(typeof held);
  } catch (error) {
    if (error instanceof SuppressedError) {
      return `${error.error.message} over ${error.suppressed.message}`;
    }
    return "other";
  }
}

async function each(): Promise<string> {
  let names = "";
  for (await using held of [new Slow("one"), new Slow("two")]) {
    names += held.name;
    if (held.name === "two") {
      return names;
    }
  }
  return "all";
}

async function line(name: string, value: Promise<string>): Promise<string> {
  const other = ticks(6);
  const text = await value;
  await other;
  const out = `${name}: ${text} [${log.join(" ")}]`;
  log.length = 0;
  return out;
}

export async function run(): Promise<string> {
  const out: string[] = [];
  out.push(await line("both", both()));
  out.push(await line("nothing", nothing(null)));
  out.push(await line("thrown", thrown()));
  out.push(await line("each", each()));
  return out.join("\n");
}
