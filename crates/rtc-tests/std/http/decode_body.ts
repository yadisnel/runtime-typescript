// The compressed bodies and the forms of the requests.
import {
  bodyLimit,
  compress,
  type ContentEncoding,
  Ctx,
  decodeBody,
  HttpError,
  type Middleware,
} from "rt:http";
import { through } from "rt:web/middleware";
import { called } from "rt:web/router";

const URL_OF_ALL = "https://a.example/up";
/** Long enough to be shorter in each coding. */
const TEXT = "hello ".repeat(40);

async function encoded(name: ContentEncoding, text: string): Promise<Uint8Array<ArrayBuffer>> {
  const req = new Request(URL_OF_ALL, { headers: { "accept-encoding": name } });
  const answer = new Response(text, { headers: { "content-type": "text/plain" } });
  const given = await through(Ctx.of(req, {}), compress({ minSize: 0 }), async () => answer);
  return await given.bytes();
}

/** What `handler` answers inside `steps`. */
async function answered(
  req: Request,
  steps: Middleware[],
  handler: (ctx: Ctx) => Promise<string>,
): Promise<string> {
  const ctx = Ctx.of(req, {});
  const inner = async (own: Ctx): Promise<Response> => new Response(await handler(own));
  try {
    const answer = await through(ctx, steps, () => called(ctx, inner, [], []));
    return await answer.text();
  } catch (error) {
    if (error instanceof HttpError) {
      const accepted = error.headers.get("accept-encoding");
      return `${error.status} ${error.message}${accepted === null ? "" : ` [${accepted}]`}`;
    }
    return error instanceof Error ? error.message : "no error";
  }
}

function sent(coding: string, body: BodyInit | null, steps: Middleware[]): Promise<string> {
  const headers = { "content-encoding": coding };
  const req = new Request(URL_OF_ALL, { method: "POST", body, headers });
  return answered(
    req,
    steps,
    async (
      ctx,
    ) => `${(await ctx.req.text()).replace(TEXT, "hello")} ${ctx.headers.has("content-encoding")}`,
  );
}

async function codings(): Promise<string[]> {
  const all = decodeBody(["br", "gzip", "zstd"]);
  const gzip = await encoded("gzip", TEXT);
  return [
    await sent("br", await encoded("br", TEXT), [all]),
    await sent("gzip", gzip, [all]),
    await sent("zstd", await encoded("zstd", TEXT), [all]),
    await sent("X-GZip", gzip, [all]),
    await sent("identity, gzip", gzip, [all]),
    await sent("identity", "as it is", []),
    await sent("gzip", null, []),
    await sent("gzip", gzip, []),
    await sent("gzip", gzip, [decodeBody(["br", "zstd"])]),
    // The folder nearest to the handler says it.
    await sent("gzip", gzip, [all, decodeBody([])]),
    await sent("gzip, gzip", gzip, [all]),
    await sent("deflate", gzip, [all]),
    await sent("br", gzip, [all]),
    await sent("gzip", "hello", [all]),
    await sent("gzip", await encoded("gzip", "a".repeat(100)), [all, bodyLimit(99)]),
    await sent("gzip", await encoded("gzip", "a".repeat(3 << 20)), [all]),
  ];
}

interface Entry {
  name: string;
  age: i64;
}

function posted(form: FormData): Request {
  return new Request(URL_OF_ALL, { method: "POST", body: form });
}

function formOf(parts: number, files: number, size = 1): FormData {
  const form = new FormData();
  for (let place = 0; place < parts; place += 1) {
    form.append("name", "x".repeat(size));
  }
  for (let place = 0; place < files; place += 1) {
    form.append("file", new File(["x"], "a.txt"));
  }
  return form;
}

async function forms(): Promise<string[]> {
  const count = async (ctx: Ctx): Promise<
    string
  > => `${[...await ctx.req.formData()].length} parts`;
  const streamed = async (ctx: Ctx): Promise<string> => {
    const { body } = ctx.req;
    return `${body?.locked} ${[...await ctx.req.clone().formData()].length}`;
  };
  const entry = formOf(0, 1);
  entry.append("name", "Ada");
  entry.append("age", "36");
  const lines = [
    await answered(posted(formOf(90, 10)), [], count),
    await answered(posted(formOf(91, 10)), [], count),
    await answered(posted(formOf(0, 11)), [], count),
    await answered(posted(formOf(1, 0, 1 << 20)), [bodyLimit(3 << 20)], count),
    await answered(posted(formOf(1, 0, (1 << 20) + 1)), [bodyLimit(3 << 20)], count),
    await answered(posted(formOf(0, 11)), [], streamed),
    await answered(posted(entry), [], async (ctx) => {
      const { name, age } = await ctx.body<Entry>();
      const files = (await ctx.req.formData()).getAll("file");
      return `${name} is ${age} with ${files.length}`;
    }),
  ];
  // The form of an answer that the program receives has what it wants.
  const form = await new Response(formOf(100, 11)).formData();
  return [...lines, `${[...form].length}`];
}

export async function run(): Promise<string> {
  return [...await codings(), ...await forms()].join("\n");
}
