// divergence: JD-104
// The body of an answer is a stream of bytes; one of texts has no bytes to send.

export async function run(): Promise<string> {
  const stream = new ReadableStream<string>({
    start(controller) {
      controller.enqueue("text");
      controller.close();
    },
  });
  try {
    return await new Response(stream).text();
  } catch (error) {
    return error instanceof TypeError ? error.name : "another error";
  }
}

console.log(await run());
