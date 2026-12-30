// @environment
// divergence: JD-125
// The getter of a `pull` is read before each call.

export async function run(): Promise<string> {
  let reads = 0;
  const stream = new ReadableStream<number>({
    get pull() {
      reads += 1;
      return (controller: ReadableStreamDefaultController<number>) => controller.enqueue(reads);
    },
  });
  const reader = stream.getReader();
  await reader.read();
  await reader.read();
  return reads === 1 ? "once" : "more than once";
}

console.log(await run());
