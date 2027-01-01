// The codings of the answers. `DecompressionStream` reads what `compress` writes.
import { type CompressOptions, compress, Ctx } from "rt:http";
import { through } from "rt:web/middleware";

const LONG = "the same line again and again\n".repeat(100);

interface Case {
  readonly accept?: string;
  readonly options?: CompressOptions;
  readonly headers?: [string, string][];
}

function textual(body: BodyInit, headers: [string, string][] = []): Response {
  return new Response(body, { headers: [["content-type", "text/plain"], ...headers] });
}

async function asked(
  answer: Response,
  { accept = "gzip, br", options = {}, headers = [] }: Case = {},
): Promise<Response> {
  const request = new Request("https://a.example/", {
    headers: [["accept-encoding", accept], ...headers],
  });
  const ctx = Ctx.of(request, {});
  const given = await through(ctx, compress(options), async () => answer);
  return new Response(given.body, { status: given.status, headers: ctx.answered(given) });
}

/** The text that a client reads, and how the answer came. */
async function read(answer: Response): Promise<string> {
  const { headers } = answer;
  const encoding = headers.get("content-encoding");
  const bytes = await answer.bytes();
  const notes = [encoding, headers.get("vary"), headers.get("etag"), headers.get("content-length")];
  if (encoding === null || encoding === "zstd") {
    return `${notes.join(" ")}: ${encoding === null ? bytes.length : bytes.length < LONG.length}`;
  }
  const plain = new Response(bytes).body
    ?.pipeThrough(new DecompressionStream(encoding === "br" ? "brotli" : "gzip"));
  const text = await new Response(plain).text();
  return `${notes.join(" ")}: ${bytes.length < text.length} ${text === LONG} ${text.length}`;
}

async function choices(): Promise<string[]> {
  const lines: string[] = [];
  const accepted = [
    "gzip, br",
    "gzip",
    "br;q=0.5, gzip;q=0.8",
    "zstd, *;q=0",
    "*",
    "identity",
    "gzip;q=0.5, identity",
    "gzip, identity;q=0.5",
    "br;q=0",
    "",
  ];
  for (const accept of accepted) {
    lines.push(`'${accept}' ${await read(await asked(textual(LONG), { accept }))}`);
  }
  lines.push(await read(await asked(textual(LONG), { options: { encodings: ["gzip"], level: 9 } })));
  return lines;
}

async function untouched(): Promise<string[]> {
  const image = new Response(LONG, { headers: [["content-type", "image/png"]] });
  const kept = await asked(textual(LONG, [["etag", "\"a\""], ["content-length", `${LONG.length}`]]));
  return [
    await read(await asked(textual("short"))),
    await read(await asked(textual("shorter"), { options: { minSize: 5 } })),
    await read(await asked(image)),
    await read(await asked(textual(LONG, [["content-encoding", "zstd"]]))),
    await read(await asked(textual(LONG, [["cache-control", "public, no-transform"]]))),
    await read(await asked(textual(LONG), { headers: [["range", "bytes=0-1"]] })),
    await read(await asked(new Response(null, { status: 204 }))),
    await read(kept),
  ];
}

async function* events(): AsyncGenerator<string> {
  yield "data: one\n\n";
  yield "data: two\n\n";
}

/** What the client has after each chunk of an answer of events. */
async function live(): Promise<string> {
  const ctx = Ctx.of(new Request("https://a.example/"), {});
  const answer = ctx.stream(events(), { headers: [["content-type", "text/event-stream"]] });
  const given = await asked(answer, { accept: "gzip" });
  const plain = given.body?.pipeThrough(new DecompressionStream("gzip")).getReader();
  const parts: string[] = [];
  for (let result = await plain?.read(); result?.done === false; result = await plain?.read()) {
    parts.push(new TextDecoder().decode(result.value).trim());
  }
  return parts.join(" | ");
}

function refused(level: i32): string {
  try {
    compress({ level });
    return "taken";
  } catch (error) {
    return error instanceof RangeError ? error.message : "another";
  }
}

export async function run(): Promise<string> {
  const huge = LONG.repeat(50);
  const long = await asked(textual(huge), { accept: "br" });
  const text = await new Response(long.body?.pipeThrough(new DecompressionStream("brotli"))).text();
  // The program answers twice with the same response.
  const same = textual(LONG);
  const twice = [await read(await asked(same)), await read(await asked(same))];
  return [
    ...await choices(),
    ...await untouched(),
    `${text === huge}`,
    ...twice,
    await live(),
    refused(0),
    refused(10),
  ].join("\n");
}
