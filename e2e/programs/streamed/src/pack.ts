import { writeFile } from "rt:fs";

type Bytes = Uint8Array<ArrayBuffer>;

/** Writes `body` with gzip at `path` and gives how many bytes came. */
export async function pack(body: ReadableStream<Bytes>, path: string): Promise<number> {
  let length = 0;
  const counted = new TransformStream<Bytes, Bytes>({
    transform(chunk, controller) {
      length += chunk.length;
      controller.enqueue(chunk);
    },
  });
  await writeFile(path, body.pipeThrough(counted).pipeThrough(new CompressionStream("gzip")));
  return length;
}
