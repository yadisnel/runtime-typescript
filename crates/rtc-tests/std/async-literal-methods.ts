// @environment
// An `async` or generator method of a literal goes where a method that gives anything, or nothing, is asked for.
interface Source {
  start(size: number): void;
  pull?(size: number): unknown;
  cancel?(): object;
  read?(): void | Promise<void>;
}

interface Items {
  all(): unknown;
  none(): void;
}

const lines: string[] = [];

async function turns(count: number): Promise<void> {
  for (let at = 0; at < count; at++) {
    await Promise.resolve();
  }
}

async function drive(source: Source): Promise<void> {
  source.start(1);
  const pulled = source.pull?.(2);
  lines.push(String(pulled instanceof Promise));
  try {
    lines.push(String(await pulled));
  } catch (error) {
    lines.push(error instanceof Error ? error.message : "");
  }
  lines.push(String(source.cancel?.() instanceof Promise));
  await source.read?.();
  await turns(4);
}

async function stream(): Promise<string> {
  const parts = new ReadableStream({
    async start(controller) {
      controller.enqueue("a");
      await Promise.resolve();
      controller.close();
    },
  });
  let out = "";
  for await (const part of parts) {
    out += String(part);
  }
  return out;
}

export async function run(): Promise<string> {
  const base = 10;
  await drive({
    async start(size) {
      await Promise.resolve();
      lines.push(`start ${size + base}`);
    },
    async pull(size) {
      return size * base;
    },
    async cancel() {
      return "gone";
    },
    async read() {
      await Promise.resolve();
      lines.push("read");
    },
  });
  await drive({
    async start() {},
    async pull() {
      throw new Error("no more");
    },
  });
  const items: Items = {
    *all() {
      yield base;
    },
    *none() {
      yield "never";
    },
  };
  items.none();
  const all = items.all();
  lines.push(typeof all, await stream());
  return lines.join("|");
}
