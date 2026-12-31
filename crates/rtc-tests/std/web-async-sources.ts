// The functions of a source, of a sink and of a transformer may be `async`.
const lines: string[] = [];

function wait(): Promise<void> {
  return new Promise((resolve) => {
    setTimeout(resolve, 1);
  });
}

async function read<T>(stream: ReadableStream<T>): Promise<string> {
  const parts: string[] = [];
  for await (const part of stream) {
    parts.push(String(part));
  }
  return parts.join();
}

async function sources(): Promise<void> {
  let left = 2;
  const given = new ReadableStream<string>({
    async start(controller) {
      controller.enqueue("start");
      await wait();
    },
    async pull(controller) {
      await wait();
      if (left-- > 0) {
        controller.enqueue(`pull ${left}`);
      } else {
        controller.close();
      }
    },
  });
  lines.push(await read(given));
  const bytes = new ReadableStream({
    type: "bytes",
    async start(controller) {
      controller.enqueue(new Uint8Array([1, 2]));
      await wait();
      controller.close();
    },
  });
  lines.push(await read(bytes));
  const cancelled = new ReadableStream({
    async start() {
      await wait();
    },
    async cancel(reason) {
      await wait();
      lines.push(`cancel ${reason}`);
    },
  });
  await cancelled.cancel(new Error("enough"));
  const broken = new ReadableStream({
    async start() {
      await wait();
      throw new RangeError("start");
    },
  });
  lines.push(await read(broken).catch((error: unknown) => `${error}`));
}

async function sinks(): Promise<void> {
  const writable = new WritableStream<string>({
    async start() {
      await wait();
      lines.push("start");
    },
    async write(chunk) {
      await wait();
      lines.push(`write ${chunk}`);
    },
    async close() {
      await wait();
      lines.push("close");
    },
  });
  const writer = writable.getWriter();
  await writer.write("a");
  await writer.close();
  const { readable, writable: end } = new TransformStream<string, string>({
    async start(controller) {
      await wait();
      controller.enqueue("first");
    },
    async transform(chunk, controller) {
      await wait();
      controller.enqueue(chunk.toUpperCase());
    },
    async flush(controller) {
      await wait();
      controller.enqueue("last");
    },
  });
  const reading = read(readable);
  const into = end.getWriter();
  await into.write("b");
  await into.close();
  lines.push(await reading);
}

export async function run(): Promise<string> {
  await sources();
  await sinks();
  return lines.join("\n");
}
