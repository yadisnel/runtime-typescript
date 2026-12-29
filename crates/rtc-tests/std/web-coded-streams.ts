// The streams of texts and the compressed ones (021 FR-006, FR-011).
const lines: string[] = [];
const out = (...values: readonly unknown[]): void => {
  lines.push(values.map(String).join(" "));
};

async function joined(stream: ReadableStream<Uint8Array<ArrayBuffer>>): Promise<Uint8Array<ArrayBuffer>> {
  const chunks: number[] = [];
  for await (const chunk of stream) {
    chunks.push(...chunk);
  }
  return new Uint8Array(chunks);
}

function streamOf<T>(...chunks: T[]): ReadableStream<T> {
  return ReadableStream.from(chunks);
}

async function failure(run: () => Promise<unknown>): Promise<string> {
  try {
    await run();
  } catch (error) {
    if (error instanceof Error) {
      return error.name;
    }
  }
  return "no error";
}

export async function run(): Promise<string> {
  const bytes = await joined(streamOf("a\ud83d", "\ude00", "ñ\ud800").pipeThrough(new TextEncoderStream()));
  out(bytes);
  const texts = streamOf(bytes.slice(0, 3), bytes.slice(3, 6), bytes.slice(6)).pipeThrough(new TextDecoderStream());
  for await (const text of texts) {
    out(JSON.stringify(text));
  }

  const text = "hello hello hello hello ".repeat(400);
  const source = new TextEncoder().encode(text);
  const formats: CompressionFormat[] = ["gzip", "deflate", "deflate-raw", "brotli"];
  for (const format of formats) {
    const packed = await joined(
      streamOf(source.slice(0, 5000), source.slice(5000)).pipeThrough(new CompressionStream(format)),
    );
    const back = await joined(
      streamOf(packed.slice(0, 7), packed.slice(7)).pipeThrough(new DecompressionStream(format)),
    );
    out(format, packed.length < 200, new TextDecoder().decode(back) === text);
    const cut = streamOf(packed.slice(0, -1)).pipeThrough(new DecompressionStream(format));
    out(format, await failure(() => joined(cut)));
  }
  const junk = streamOf(new Uint8Array([1, 2, 3])).pipeThrough(new DecompressionStream("gzip"));
  out(await failure(() => joined(junk)));
  // What `zlib.gzipSync("hello hello hello")` gives.
  const other = [
    31, 139, 8, 0, 0, 0, 0, 0, 0, 19, 203, 72, 205, 201,
    201, 87, 200, 64, 144, 0, 128, 136, 249, 229, 17, 0, 0, 0,
  ];
  const read = streamOf(new Uint8Array(other)).pipeThrough(new DecompressionStream("gzip"));
  out(new TextDecoder().decode(await joined(read)));
  return lines.join("\n");
}
