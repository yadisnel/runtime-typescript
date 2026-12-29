import { Channel, select } from "rt:sync";

const lines: string[] = [];

async function later<T>(turns: number, value: T): Promise<T> {
  for (let i = 0; i < turns; i += 1) {
    await undefined;
  }
  return value;
}

async function failing(turns: number): Promise<number> {
  await later(turns, 0);
  throw new Error(`failed after ${turns}`);
}

/** Two branches with values of different types: the key says which one it is. */
async function either(count: number, text: number): Promise<string> {
  const first = await select({ count: later(count, 7), text: later(text, "seven") });
  if (first.key === "count") {
    return `${first.key} ${first.value + 1}`;
  }
  return `${first.key} ${first.value.toUpperCase()}`;
}

async function many(): Promise<void> {
  const first = await select({
    object: later(9, { x: 1, y: [2, 3] }),
    list: later(3, [4, 5]),
    nothing: later<void>(8, undefined),
    maybe: later<string | null>(7, null),
  });
  switch (first.key) {
    case "object":
      lines.push(`object ${first.value.x + first.value.y.length}`);
      break;
    case "list":
      lines.push(`list ${first.value.join("+")}`);
      break;
    default:
      lines.push(`${first.key}`);
  }
}

async function errors(): Promise<void> {
  try {
    const first = await select({ bad: failing(2), good: later(8, 1) });
    lines.push(first.key);
  } catch (error) {
    lines.push(error instanceof Error ? error.message : "no error");
  }
  const first = await select({ bad: failing(8), good: later(2, 1) });
  lines.push(`${first.key} ${first.value}`);
  await later(20, 0);
}

/** The values of a channel until a promise says to stop. */
async function untilStopped(): Promise<void> {
  const channel = new Channel<number>(1);
  const { promise: stopped, resolve: stop } = Promise.withResolvers<string>();
  const produce = async (): Promise<void> => {
    for (let i = 0; i < 3; i += 1) {
      await channel.send(i);
    }
    await later(10, 0);
    stop("stopped");
  };
  const producing = produce();
  let sum = 0;
  for (;;) {
    const first = await select({ stopped, value: channel.recv() });
    if (first.key === "stopped") {
      lines.push(`${first.value} ${sum}`);
      break;
    }
    sum += (first.value ?? 0) + 1;
  }
  await producing;
}

export async function run(): Promise<string> {
  lines.push(await either(1, 5), await either(5, 1), await either(3, 3));
  await many();
  await errors();
  await untilStopped();
  const only = await select({ one: later(1, 1) });
  lines.push(`${only.key} ${only.value}`);
  return lines.join("\n");
}
