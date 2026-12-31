// @environment
// The types of the library have no private members, so a program may use an object of one class of `std/` as one of
// another, or a literal: each read goes by the object.
async function controllers(): Promise<string> {
  const said: string[] = [];
  const seen: ReadableStreamDefaultController<unknown>[] = [];
  new ReadableStream<string>({ start(c): void { seen.push(c as ReadableStreamDefaultController<unknown>); } });
  const bytes = new ReadableStream({
    type: "bytes",
    start(c: ReadableByteStreamController): void {
      const same: ReadableStreamDefaultController<unknown> = c;
      seen.push(same);
      same.enqueue(new Uint8Array([1, 2, 3]));
    },
  });
  for (const controller of seen) { said.push(String(controller.desiredSize)); }
  const first = await bytes.getReader().read();
  said.push(String(first.value?.length));
  seen[1]?.close();
  said.push(String(seen[1]?.desiredSize));
  return said.join(" ");
}

function weak(): string {
  const key = {};
  const map = new Map<object, number>([[key, 7]]);
  const byKey: WeakMap<object, number> = map;
  const own = new WeakMap<object, number>([[key, 8]]);
  const keys: WeakSet<object> = new Set<object>([key]);
  const both = [byKey, own].map((held) => held.get(key));
  byKey.set({}, 1);
  return `${both.join(",")} ${map.size} ${keys.has(key)} ${keys.has({})} ${new WeakSet<object>().has(key)}`;
}

function literals(): string {
  const strategy: CountQueuingStrategy = { highWaterMark: 3, size: () => 1 };
  const pair: TransformStream<string, string> = {
    readable: new ReadableStream<string>(),
    writable: new WritableStream<string>(),
  };
  const real = new TransformStream<string, string>();
  const locked = [pair, real].map((one) => one.readable.locked);
  let calls = 0;
  const controller: AbortController = { signal: new AbortController().signal, abort(): void { calls += 1; } };
  for (const one of [controller, new AbortController()]) { one.abort(); }
  const mark: PerformanceMeasure = performance.mark("start");
  return `${strategy.highWaterMark} ${locked.join(",")} ${calls} ${controller.signal.aborted} ${mark.name}`;
}

async function refused(): Promise<string> {
  const fake: WritableStream<string> = {
    locked: false,
    abort: () => Promise.resolve(),
    close: () => Promise.resolve(),
    getWriter: () => new WritableStream<string>().getWriter(),
  };
  const source = new ReadableStream<string>({ start(c): void { c.enqueue("a"); c.close(); } });
  let kind = "none";
  try {
    await source.pipeTo(fake);
  } catch (error) {
    kind = error instanceof TypeError ? "TypeError" : "other";
  }
  return `${kind} ${fake.locked} ${new WritableStream<string>().locked}`;
}

export async function run(): Promise<string> {
  return [await controllers(), weak(), literals(), await refused()].join(" | ");
}
