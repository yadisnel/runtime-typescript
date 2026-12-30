// Streams of what has no values: an empty list and a generator of `never` (021 FR-005).
function* none<T>(): Generator<T> {}

async function* noneLater<T>(): AsyncGenerator<T> {}

async function lengthOf(stream: ReadableStream<unknown>): Promise<number> {
  let length = 0;
  for await (const _ of stream) {
    length += 1;
  }
  return length;
}

function body(has: boolean): ReadableStream<Uint8Array> | undefined {
  return has ? (new Response("abc").body ?? undefined) : undefined;
}

async function bytesOf(has: boolean): Promise<number> {
  let bytes = 0;
  for await (const chunk of body(has) ?? ReadableStream.from([])) {
    bytes += chunk.length;
  }
  return bytes;
}

export async function run(): Promise<string> {
  const texts: ReadableStream<string> = ReadableStream.from([]);
  const lengths = [
    await lengthOf(ReadableStream.from([])),
    await lengthOf(texts),
    await lengthOf(ReadableStream.from(none<never>())),
    await lengthOf(ReadableStream.from(noneLater<never>())),
    await lengthOf(ReadableStream.from(new Set<never>())),
    await lengthOf(ReadableStream.from([1, 2])),
  ];
  return [...lengths, await bytesOf(true), await bytesOf(false)].join(" ");
}
