// The service worker of a site: its address, the script of the pages that starts it, and what the server says of the answers
// that a browser may not keep.
// @std: ui/worker, web/still_calls
// @filename: main.ts
import { Ctx } from "rt:http";
import { worker } from "rt:ui/worker";
import { replacePage } from "rt:web/still_calls";
import { page } from "./page.tsx";

function asked(path: string, headers: HeadersInit = {}): Ctx {
  return Ctx.of(new Request(`https://a.example${path}`, { headers }), {});
}

async function script(path: string): Promise<string> {
  const text = await (await page(asked(path))).text();
  return /<script.*<\/script>/.exec(text)?.[0] ?? "no script";
}

/** What the caches may do with an answer with those headers, whose usual rules are `usual`. */
function kept(usual: string | null, own: HeadersInit, headers: HeadersInit = {}): string {
  const ctx = asked("/", headers);
  if (usual !== null) {
    ctx.default$("cache-control", usual);
  }
  return ctx.answered(new Response("", { headers: own })).get("cache-control") ?? "nothing";
}

export async function run(): Promise<string> {
  const lines = [await script("/")];
  const none = worker({ precache: "none" });
  lines.push(await script("/"));
  try {
    await none(asked("/sw.js"));
  } catch (error) {
    lines.push(`${error}`);
  }
  const handler = worker({ precache: "assets" });
  const ctx = asked("/sw.js");
  await replacePage(ctx.served$, { address: "/sw.js", headers: [], html: "work();" }, "m");
  const answer = await handler(ctx);
  lines.push(`${answer.headers.get("content-type")} ${answer.headers.get("cache-control")} ${await answer.text()}`);
  lines.push(await script("/"));
  lines.push(await script("/?_rt_segments=root"));

  const cookie = { "set-cookie": "id=1" };
  const everybody = "public, max-age=0, s-maxage=60";
  lines.push(kept(everybody, {}));
  lines.push(kept(everybody, cookie));
  lines.push(kept("private, no-store", cookie));
  lines.push(kept(null, cookie));
  lines.push(kept(null, { ...cookie, "cache-control": everybody }));
  lines.push(kept(null, { ...cookie, "cache-control": everybody }, { "rt-precache": "1" }));
  lines.push(kept(null, { "cache-control": everybody }, { "rt-precache": "1" }));
  return lines.join("\n");
}
// @filename: page.tsx
import type { Ctx } from "rt:http";
import { drawn } from "rt:ui/page";

export async function page(ctx: Ctx): Promise<Response> {
  return await drawn(ctx, () => <html><body>a</body></html>, []);
}
