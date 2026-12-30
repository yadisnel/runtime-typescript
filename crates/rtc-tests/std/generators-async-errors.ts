// The errors of an `async` generator that waits after its caller left it (009 FR-006, 010 FR-004): the stack of each one
// looks for who waits for the code that runs, and the generator has no promise.

const lines: string[] = [];

async function tick(): Promise<void> {
  await Promise.resolve();
}

async function fails(name: string): Promise<void> {
  await tick();
  throw new Error(name);
}

async function* counted(): AsyncGenerator<number, void, void> {
  try {
    await tick();
    yield 1;
    yield 2;
  } finally {
    await tick();
    lines.push(new Error("left").message);
    try {
      await fails("inside");
    } catch (error) {
      lines.push(error instanceof Error ? error.message : "another");
    }
  }
}

export async function run(): Promise<string> {
  for await (const value of counted()) {
    lines.push(`${value}`);
    break;
  }
  const thrown = counted();
  await thrown.next();
  try {
    await thrown.throw(new Error("given"));
  } catch (error) {
    lines.push(error instanceof Error ? error.message : "another");
  }
  for await (const value of counted()) {
    lines.push(`${value}`);
  }
  return lines.join(" ");
}
