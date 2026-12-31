// The handlers and the middleware that a module makes once answer several requests, and calls outside any request: while
// the module loads and from timers. What one call leaves for the next ones is there after its memory has gone.
// @requests: 3
// @std: web/context, web/router, http/site_files
import { compress, Ctx, HttpError, middleware, rateLimit } from "rt:http";
import { robots } from "rt:http/site_files";
import { Duration } from "rt:time";
import { through } from "rt:web/middleware";
import { Served } from "rt:web/served";

interface Kept {
  readonly url: URL;
  readonly answer: Response;
}

const CLIENT = "2001:db8::9";
const OWN = "10.0.0.1";

const made: string[] = [];
let last: Kept | undefined;
let turn = 0;

const rules = robots(async () => {
  made.push(`robots ${made.length}`);
  return { rules: [{ userAgent: ["a", "b"], disallow: "/admin" }, { allow: "/" }] };
});
const limited = rateLimit({ limit: 2, window: Duration.hours(1) });
const compressed = compress();
const remembered = middleware(async (ctx, next) => {
  last = { url: ctx.url, answer: await next() };
  return new Response("kept");
});

function received(ip: string, name: string): Ctx {
  const headers = { "accept-encoding": "gzip" };
  const request = new Request(`https://a.example/robots.txt?${name}`, { headers });
  return Ctx.received$(request, ip, new Served(0));
}

async function limitedAnswer(ctx: Ctx): Promise<string> {
  try {
    const answer = await through(ctx, limited, async () => new Response("ok"));
    return await answer.text();
  } catch (error) {
    return error instanceof HttpError ? `${error.status}` : "another";
  }
}

/** What the call before this one left. */
async function left(): Promise<string> {
  const before = last;
  return before === undefined ? "none" : `${before.url.search} ${await before.answer.text()}`;
}

/** Calls every handler for the client at `ip`. */
async function answered(ip: string, name: string): Promise<string> {
  const ctx = received(ip, name);
  const text = await (await rules(ctx)).text();
  const answer = await through(ctx, compressed, async () => new Response("a".repeat(5000)));
  const encoding = answer.headers.get("content-encoding") ?? "none";
  const before = await left();
  await through(ctx, remembered, async () => new Response(`answer ${name}`));
  return `${text.length} ${await limitedAnswer(ctx)} ${encoding} (${before})`;
}

/** The same from a timer, which is outside the request that waits for it. */
function fromTimer(name: string): Promise<string> {
  return new Promise((resolve) => {
    setTimeout(() => resolve(answered(OWN, name)), 1);
  });
}

const loaded = await answered(OWN, "load");
const timed = await fromTimer("timer");

export async function run(): Promise<string> {
  const name = `${turn}`;
  turn += 1;
  const text = await (await rules(received(CLIENT, name))).text();
  const own = await answered(CLIENT, name);
  const late = await fromTimer(`late ${name}`);
  return [JSON.stringify(text), made.join(), loaded, timed, own, late].join(" | ");
}
