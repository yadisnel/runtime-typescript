// The streams of bytes and their readers with a buffer of their own (021 FR-005).
const lines: string[] = [];
const out = (...values: readonly unknown[]): void => {
  lines.push(values.map(String).join(" "));
};

export async function run(): Promise<string> {
  const stream = new ReadableStream({
    type: "bytes",
    start: (output) => {
      output.enqueue(new Uint8Array([1, 2, 3, 4, 5]));
      output.enqueue(new Uint8Array([6]));
      output.close();
    },
  });
  const reader = stream.getReader({ mode: "byob" });
  const given = new Uint8Array(4);
  const first = await reader.read(given);
  out(first.done, first.value, given.byteLength);
  const second = await reader.read(new Uint8Array(new ArrayBuffer(8), 2, 4));
  out(second.done, second.value, second.value?.byteOffset);
  const third = await reader.read(new Uint8Array(3));
  out(third.done, third.value?.length);
  reader.releaseLock();

  let next = 0;
  const filled = new ReadableStream({
    type: "bytes",
    pull: (output) => {
      const request = output.byobRequest;
      const view = request?.view;
      if (request !== null && view !== null && view !== undefined) {
        const bytes = new Uint8Array(view.buffer, view.byteOffset, view.byteLength);
        next += 1;
        bytes[0] = next;
        request.respond(1);
      }
    },
  });
  const words = filled.getReader({ mode: "byob" });
  const pair = await words.read(new Uint16Array(2));
  out(pair.value?.length, pair.value?.byteLength, next);
  const whole = await words.read(new Uint8Array(4), { min: 3 });
  out(whole.value, next);
  await words.cancel();

  const replaced = new ReadableStream({
    type: "bytes",
    pull: (output) => {
      const request = output.byobRequest;
      const view = request?.view;
      if (request !== null && view !== null && view !== undefined) {
        const shorter = new Uint8Array(view.buffer, view.byteOffset, 2);
        shorter.set([8, 9]);
        request.respondWithNewView(shorter);
      }
    },
  });
  const other = await replaced.getReader({ mode: "byob" }).read(new Uint8Array(5));
  out(other.done, other.value);

  const automatic = new ReadableStream({
    type: "bytes",
    autoAllocateChunkSize: 4,
    pull: (output) => {
      const view = output.byobRequest?.view;
      out("asked for", view?.byteLength);
      output.byobRequest?.respond(2);
      output.close();
    },
  });
  for await (const chunk of automatic) {
    out(chunk);
  }

  const [one, two] = new ReadableStream({
    type: "bytes",
    start: (output) => {
      output.enqueue(new Uint8Array([7, 8]));
      output.close();
    },
  }).tee();
  const left = await one.getReader({ mode: "byob" }).read(new Uint8Array(8));
  const right = await two.getReader().read();
  out(left.value, right.value);
  return lines.join("\n");
}
