// A few bytes that say many are decompressed in parts, and each part waits for its reader.
const SIZE = 8 * 1024 * 1024;
const MOST = 3 * 1024 * 1024;

function streamOf<T>(...chunks: T[]): ReadableStream<T> {
  return ReadableStream.from(chunks);
}

export async function run(): Promise<string> {
  const lines: string[] = [];
  const formats: CompressionFormat[] = ["gzip", "deflate", "deflate-raw", "brotli"];
  for (const format of formats) {
    const packed: number[] = [];
    for await (const chunk of streamOf(new Uint8Array(SIZE)).pipeThrough(
      new CompressionStream(format),
    )) {
      packed.push(...chunk);
    }
    const input = new Uint8Array(packed);
    let total = 0;
    let largest = 0;
    for await (const part of streamOf(input).pipeThrough(new DecompressionStream(format))) {
      total += part.length;
      largest = Math.max(largest, part.length);
    }
    lines.push(`${format} ${input.length < 16_384} ${total === SIZE} ${largest < MOST}`);

    // One read and no more: the rest is never made.
    const stream = new DecompressionStream(format);
    const writer = stream.writable.getWriter();
    const written = writer.write(input).then(() => "written", () => "refused");
    const reader = stream.readable.getReader();
    const { value } = await reader.read();
    lines.push(`${format} ${(value?.length ?? 0) < MOST}`);
    await reader.cancel();
    lines.push(`${format} ${await written}`);

    // A write whose bytes a reader waits for ends without another read.
    const short = new DecompressionStream(format);
    const read = short.readable.getReader().read();
    const small: number[] = [];
    for await (const chunk of streamOf(new Uint8Array(5)).pipeThrough(
      new CompressionStream(format),
    )) {
      small.push(...chunk);
    }
    await short.writable.getWriter().write(new Uint8Array(small));
    lines.push(`${format} ${(await read).value?.length ?? 0}`);
  }
  return lines.join("\n");
}
