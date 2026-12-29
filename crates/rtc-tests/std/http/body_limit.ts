// How long the bodies of the requests are (033 FR-009). These requests are of no server, so their bodies are here; one on
// its way is in the tests of `crates/rt-std-http`.
import { bodyLimit, Ctx, HttpError, type Middleware } from "rt:http";
import { through } from "rt:web/middleware";
import { called } from "rt:web/router";

function show(error: unknown): string {
  if (error instanceof HttpError) {
    return `${error.status} ${error.message}`;
  }
  return error instanceof RangeError ? `RangeError: ${error.message}` : "another error";
}

/** What a handler answers inside `steps` to a request with `body`. */
async function sent(body: BodyInit | null, steps: Middleware[]): Promise<string> {
  const ctx = Ctx.of(new Request("https://a.example/up", { method: "POST", body }), {});
  const handler = async (own: Ctx): Promise<Response> => {
    const { length } = await own.req.bytes();
    return new Response(`${length} bytes`);
  };
  try {
    const answer = await through(ctx, steps, () => called(ctx, handler, [], []));
    return await answer.text();
  } catch (error) {
    return show(error);
  }
}

/** What a middleware that has read the body leaves for the limit. */
async function read(): Promise<string> {
  const ctx = Ctx.of(new Request("https://a.example/up", { method: "POST", body: "hello" }), {});
  const text = await ctx.req.text();
  const answer = await through(
    ctx,
    [bodyLimit(4)],
    () => called(ctx, async () => new Response(`${text} was read`), [], []),
  );
  return await answer.text();
}

function refused(bytes: i64): string {
  try {
    bodyLimit(bytes);
    return "taken";
  } catch (error) {
    return show(error);
  }
}

export async function run(): Promise<string> {
  const stream = new ReadableStream<Uint8Array>({
    start: (controller) => {
      controller.enqueue(new Uint8Array(9));
      controller.close();
    },
  });
  return [
    await sent("hello", []),
    await sent("hell", [bodyLimit(4)]),
    await sent("hello", [bodyLimit(4)]),
    await sent("ñañ", [bodyLimit(4)]),
    await sent(new Uint8Array(5), [bodyLimit(4)]),
    await sent(null, [bodyLimit(4)]),
    // The limit nearest to the handler counts.
    await sent("hello", [bodyLimit(4), bodyLimit(5)]),
    await sent("hello", [bodyLimit(5), bodyLimit(4)]),
    await sent(stream, [bodyLimit(4)]),
    await read(),
    refused(0),
    refused(-1),
    refused(1),
  ].join("\n");
}
