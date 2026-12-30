// The pages that the build makes and those that a core makes again.
// @std: ui/still, web/still_calls
// @filename: main.ts
import { Ctx } from "rt:http";
import { Duration, Instant } from "rt:time";
import { segment, segments, start, still, taken } from "rt:ui/still";
import { currentPage, replacePage } from "rt:web/still_calls";
import { cookiePage, failing, page, waiting } from "./page.tsx";

const SITE = "https://a.example";

function asked(path: string): Ctx {
  return Ctx.of(new Request(`https://a.example${path}`, { headers: { cookie: "a=1" } }), {});
}

/** What the build gets of a page, or its error. */
async function built(work: Promise<void>): Promise<string> {
  await work;
  try {
    return taken();
  } catch (error) {
    return `${error}`;
  }
}

/** What a request of `/x` at `path` gets: who made it, what the caches may do with it and its version. */
async function ofRequest(path: string): Promise<string> {
  const ctx = asked(path);
  const response = await still(ctx, SITE, "/x", [], "1s", page);
  const headers = ctx.answered(response);
  const text = await response.text();
  const version = /v\d+/.exec(text)?.[0] ?? text;
  return `${headers.get("x-of")} ${headers.get("cache-control")} ${version}`;
}

async function sleep(millis: number): Promise<void> {
  await new Promise<void>((resolve) => {
    setTimeout(resolve, millis);
  });
}

export async function run(): Promise<string> {
  const lines = [await built(start(SITE, "/", null, async () => [[]], page))];
  const paths = async (): Promise<string[][]> => [
    [segment("a b"), ...segments(["c", "d/e"])],
    [segment(7)],
  ];
  lines.push(await built(start(SITE, "/:one/*rest", "10m", paths, page)));
  lines.push(await built(start(SITE, "//b.example/x", Duration.seconds(1), async () => [[]], page)));

  // What stops a build.
  lines.push(await built(start("", "/", null, async () => [[]], page)));
  lines.push(await built(start("shop", "/", null, async () => [[]], page)));
  lines.push(await built(start(SITE, "/", null, async () => [[]], cookiePage)));
  lines.push(await built(start(SITE, "/", null, async () => [[]], failing)));
  lines.push(await built(start(SITE, "/", null, async () => [[]], async (ctx) => ctx.notFound())));
  lines.push(await built(start(SITE, "/", "soon", async () => [[]], page)));
  lines.push(await built(start(SITE, "/", "0s", async () => [[]], page)));
  lines.push(await built(start(SITE, "/:id", null, async () => [[segment("")]], page)));
  void start(SITE, "/", null, async () => [[]], waiting);
  lines.push(await built(Promise.resolve()));

  // Nobody has made this one: it is of the request.
  lines.push(await ofRequest("/x"));

  // And these are of the core, with the first renewal at once and the next ones a second apart.
  const { served$ } = asked("/x");
  await replacePage(served$, { address: "/x", headers: ["x-of", "build"], html: "<p>first" }, "m");
  const began = Instant.now();
  for (const wait of [0, 10, 500, 600, 10]) {
    await sleep(wait);
    lines.push(await ofRequest("/x"));
  }
  lines.push(`${began.elapsed().totalMillis() >= 1000}`);
  // A browser that has the layouts on the screen gets what they have inside, which is of its request.
  lines.push(await ofRequest("/x?_rt_segments=a"));
  lines.push(`${currentPage(served$, "/y") === undefined}`);
  return lines.join("\n");
}
// @filename: page.tsx
import type { Ctx } from "rt:http";
import { drawn } from "rt:ui/page";

let version = 0;

export async function page(ctx: Ctx, values: readonly string[]): Promise<Response> {
  version += 1;
  const { origin } = ctx.url;
  ctx.header("x-of", "page");
  return await drawn(ctx, () => <p title={origin}>v{version} {values.join("|")}</p>, []);
}

/** One that needs the request. */
export async function cookiePage(ctx: Ctx): Promise<Response> {
  const name = ctx.cookies.get("a") ?? "";
  return await drawn(ctx, () => <p>{name}</p>, []);
}

export async function failing(ctx: Ctx): Promise<Response> {
  return await drawn(ctx, () => {
    throw new Error("no data");
  }, []);
}

export async function waiting(ctx: Ctx): Promise<Response> {
  await new Promise<void>(() => {});
  return ctx.text("never");
}
