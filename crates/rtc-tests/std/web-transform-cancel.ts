// A write of a `TransformStream` whose readable end is cancelled: a chunk that has room goes through, and one that waits for
// room fails with the reason of the cancel, at whatever moment it comes.
function outcome(work: Promise<unknown>): Promise<string> {
  return work.then(() => "done", (error: unknown) => `${error}`);
}

async function turns(count: number): Promise<void> {
  for (let at = 0; at < count; at += 1) {
    await undefined;
  }
}

async function withRoom(): Promise<string> {
  const { readable, writable } = new TransformStream<string, string>({}, undefined, {
    highWaterMark: 1,
  });
  const writer = writable.getWriter();
  // The stream has started by then.
  await turns(10);
  const written = outcome(writer.write("a"));
  const cancelled = outcome(readable.cancel(new Error("left")));
  return `${await written} ${await cancelled} ${await outcome(writer.closed)}`;
}

async function withReader(count: number): Promise<string> {
  const { readable, writable } = new TransformStream<string, string>();
  const reader = readable.getReader();
  const writer = writable.getWriter();
  const written = outcome(writer.write("a"));
  const read = reader.read();
  await turns(count);
  const cancelled = outcome(reader.cancel(new Error("left")));
  const { value } = await read;
  const isRight = await written === (value === "a" ? "done" : "Error: left");
  return `${isRight} ${await cancelled} ${await outcome(writer.closed)}`;
}

// The types of TypeScript have no `cancel` yet.
const FAILING = {
  cancel(): void {
    throw new Error("worse");
  },
  transform(chunk: string, controller: TransformStreamDefaultController<string>): void {
    controller.enqueue(chunk);
  },
};

async function withFailure(count: number): Promise<string> {
  const { readable, writable } = new TransformStream<string, string>(FAILING);
  const reader = readable.getReader();
  const writer = writable.getWriter();
  const written = outcome(writer.write("a"));
  const read = reader.read();
  await turns(count);
  const cancelled = outcome(reader.cancel(new Error("left")));
  const { value } = await read;
  return `${await written === (value === "a" ? "done" : "Error: worse")} ${await cancelled}`;
}

export async function run(): Promise<string> {
  const lines = new Set<string>();
  lines.add(await withRoom());
  for (let count = 0; count < 12; count += 1) {
    lines.add(await withReader(count));
    lines.add(await withFailure(count));
  }
  return [...lines].join("\n");
}
