/** The milliseconds between two chunks. */
export const EVERY = 100;
const TICKS = 5;

/** A chunk every `EVERY` milliseconds. */
export function ticks(): ReadableStream<Uint8Array> {
  const encoder = new TextEncoder();
  let count = 0;
  return new ReadableStream<Uint8Array>({
    async pull(controller) {
      await new Promise<void>((resolve) => {
        setTimeout(() => resolve(), EVERY);
      });
      count += 1;
      controller.enqueue(encoder.encode(`tick ${count}\n`));
      if (count === TICKS) {
        controller.close();
      }
    },
  });
}
