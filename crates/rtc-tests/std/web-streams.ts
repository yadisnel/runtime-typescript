// The streams with chunks of any type (021 FR-005).
const lines: string[] = [];
const out = (...values: readonly unknown[]): void => {
  lines.push(values.map(String).join(" "));
};

async function failure(run: () => Promise<unknown>): Promise<string> {
  try {
    await run();
  } catch (error) {
    if (error instanceof Error) {
      return `${error.name}`;
    }
    return "another value";
  }
  return "no error";
}

async function reads(): Promise<void> {
  let pulls = 0;
  const stream = new ReadableStream<number>({
    start: (output) => output.enqueue(0),
    pull: (output) => {
      pulls += 1;
      out("pull", pulls, output.desiredSize);
      output.enqueue(pulls);
      if (pulls === 3) {
        output.close();
      }
    },
  }, { highWaterMark: 2 });
  out(stream.locked);
  const reader = stream.getReader();
  out(stream.locked, await failure(async () => stream.getReader()));
  let step = await reader.read();
  while (!step.done) {
    out("read", step.value);
    step = await reader.read();
  }
  await reader.closed;
  reader.releaseLock();
  out(stream.locked, await failure(() => reader.read()));
}

async function ends(): Promise<void> {
  const reasons: string[] = [];
  const cancelled = new ReadableStream<string>({
    pull: (output) => output.enqueue("a"),
    cancel: (reason) => {
      reasons.push(String(reason));
    },
  });
  for await (const chunk of cancelled) {
    out(chunk);
    break;
  }
  out(reasons.length, cancelled.locked);
  const kept = ReadableStream.from([1, 2, 3]);
  for await (const chunk of kept.values({ preventCancel: true })) {
    out(chunk);
    break;
  }
  const rest: number[] = [];
  for await (const chunk of kept) {
    rest.push(chunk);
  }
  out(rest);
  const broken = new ReadableStream<string>({
    start: (output) => {
      output.enqueue("lost");
      output.error(new RangeError("broken"));
    },
  });
  out(await failure(() => broken.getReader().read()));
  const thrown = new ReadableStream<string>({
    pull: () => {
      throw new SyntaxError("thrown");
    },
  });
  out(await failure(() => thrown.getReader().read()));
}

async function tees(): Promise<void> {
  const [one, two] = ReadableStream.from(["a", "b"]).tee();
  const all: string[] = [];
  for await (const chunk of one) {
    all.push(chunk);
  }
  for await (const chunk of two) {
    all.push(chunk);
  }
  out(all);
}

async function writes(): Promise<void> {
  const stream = new WritableStream<string>({
    start: () => out("start"),
    write: async (chunk) => {
      await Promise.resolve();
      out("write", chunk);
    },
    close: () => out("close"),
    abort: (reason) => out("abort", reason),
  }, new CountQueuingStrategy({ highWaterMark: 2 }));
  const writer = stream.getWriter();
  out(stream.locked, writer.desiredSize);
  const first = writer.write("a");
  const second = writer.write("b");
  out(writer.desiredSize);
  await Promise.all([first, second]);
  await writer.ready;
  out(writer.desiredSize);
  await writer.close();
  await writer.closed;
  out(await failure(() => writer.write("c")));

  const failing = new WritableStream<number>({
    write: (chunk) => {
      if (chunk === 2) {
        throw new RangeError("two");
      }
    },
  });
  const other = failing.getWriter();
  await other.write(1);
  out(await failure(() => other.write(2)), await failure(() => other.write(3)), await failure(() => other.closed));

  const aborted = new WritableStream<number>({ abort: (reason) => out("abort", reason) });
  await aborted.abort(new Error("stop"));
  out(await failure(() => aborted.getWriter().closed));
}

async function pipes(): Promise<void> {
  const seen: number[] = [];
  const doubled = new TransformStream<number, number>({
    start: (output) => output.enqueue(-1),
    transform: (chunk, output) => {
      output.enqueue(chunk);
      output.enqueue(chunk * 2);
    },
    flush: (output) => output.enqueue(100),
  });
  await ReadableStream.from([1, 2, 3]).pipeThrough(doubled).pipeTo(new WritableStream({
    write: (chunk) => {
      seen.push(chunk);
    },
  }));
  out(seen);

  const controller = new AbortController();
  const endless = new ReadableStream<number>({
    pull: (output) => output.enqueue(1),
    cancel: (reason) => out("cancel", reason instanceof Error && reason.name),
  });
  let count = 0;
  const sink = new WritableStream<number>({
    write: () => {
      count += 1;
      if (count === 5) {
        controller.abort();
      }
    },
    abort: (reason) => out("abort", reason instanceof Error && reason.name),
  });
  out(await failure(() => endless.pipeTo(sink, { signal: controller.signal })), count, endless.locked);

  const cut = new TransformStream<number, number>({
    transform: (chunk, output) => {
      output.enqueue(chunk);
      output.terminate();
    },
  });
  const taken: number[] = [];
  const pipe = failure(() => ReadableStream.from([7, 8]).pipeTo(cut.writable, { preventCancel: true }));
  for await (const chunk of cut.readable) {
    taken.push(chunk);
  }
  out(taken, await pipe);
}

export async function run(): Promise<string> {
  await reads();
  await ends();
  await tees();
  await writes();
  await pipes();
  const size = new ByteLengthQueuingStrategy({ highWaterMark: 16 });
  out(size.highWaterMark, size.size(new Uint8Array(5)), new CountQueuingStrategy({ highWaterMark: 3 }).size("abc"));
  return lines.join("\n");
}
