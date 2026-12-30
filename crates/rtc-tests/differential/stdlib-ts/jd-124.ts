// divergence: JD-124
// A chunk is always given.

const writer = new WritableStream<string>({
  write: (chunk) => {
    console.log(chunk);
  },
}).getWriter();
await writer.write();
