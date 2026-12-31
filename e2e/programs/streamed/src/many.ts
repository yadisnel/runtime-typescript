const CHUNK = 64 * 1024;
const CHUNKS = 16 * 1024;

/** 1 GiB of bytes that gzip makes smaller. */
export function many(): ReadableStream<Uint8Array<ArrayBuffer>> {
  let count = 0;
  return new ReadableStream<Uint8Array<ArrayBuffer>>({
    pull(controller) {
      controller.enqueue(new Uint8Array(CHUNK).fill(count % 251));
      count += 1;
      if (count === CHUNKS) {
        controller.close();
      }
    },
  });
}
