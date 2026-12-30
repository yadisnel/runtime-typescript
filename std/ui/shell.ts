// The pages with `prerender = "partial"`: the build makes their shell, and each request gets it at once, with
// what goes in its holes after it.
// @internal

import { forgetFlash } from "../http/fn/flash_cookie.ts";
import { error as report } from "../lang/console.ts";
import { retyped } from "../lang/native.ts";
import { Uint8Array } from "../lang/typed_arrays.ts";
import { Body } from "../web/body.ts";
import { END, FLUSH } from "../web/coding.ts";
import type { Ctx } from "../web/context.ts";
import { TextEncoder } from "../web/encoding.ts";
import { ReadableStream } from "../web/readable.ts";
import { Response as Answer } from "../web/response.ts";
import { type OpenShell, openShell } from "../web/still_calls.ts";
import { Holes } from "./holes.ts";
import { keptPage, startWith, wholeAnswer } from "./still.ts";
import type { Draw, Period } from "./still_page.ts";

/** What is of one request is kept by nobody. */
const CACHE_CONTROL = "private, no-cache";

/** Makes the shells of `pattern`, as `start` of `rt:ui/still` does with whole pages. */
export async function startShell(
  site: string,
  pattern: string,
  period: Period | null,
  paths: () => Promise<string[][]>,
  draw: Draw,
): Promise<void> {
  await startWith(site, pattern, period, paths, draw, () => Holes.ofShell());
}

/** The shell, and then what `draw` renders for the holes of the page. */
async function* sent(
  ctx: Ctx,
  { bytes, coding }: OpenShell,
  holes: Holes,
  values: readonly string[],
  draw: Draw,
): AsyncGenerator<Uint8Array, void, void> {
  yield bytes;
  const encoder = new TextEncoder();
  try {
    ctx.holes$ = holes;
    await draw(ctx, values);
    if (holes.rest === null) {
      throw new Error(
        `The page \`${ctx.url.pathname}\` gave another answer after its shell had gone`,
      );
    }
    for await (const chunk of holes.rest) {
      const written = encoder.encode(chunk);
      yield coding === undefined ? written : coding.give(written, FLUSH);
    }
  } catch (error) {
    // The shell has gone with a 200, and what it shows in the holes stays.
    report(error);
  }
  if (coding !== undefined) {
    yield coding.give(new Uint8Array(), END);
  }
}

/** The answer with the page of `pattern`, whose shell the core has. Without it, all is rendered for the request. */
export async function shell(
  ctx: Ctx,
  site: string,
  pattern: string,
  values: readonly string[],
  period: Period | null,
  draw: Draw,
): Promise<Response> {
  const page = keptPage(ctx, [site, pattern], values, period, draw, () => Holes.ofShell());
  if (page === undefined) {
    return await draw(ctx, values);
  }
  const { holes } = page;
  if (holes === undefined) {
    return wholeAnswer(ctx, page);
  }
  const open = openShell(ctx.served$, page.address);
  if (open === undefined) {
    return await draw(ctx, values);
  }
  forgetFlash(ctx);
  const headers = page.headers();
  if (open.encoding !== "") {
    headers.set("content-encoding", open.encoding);
  }
  headers.append("vary", "accept-encoding");
  ctx.default$("cache-control", CACHE_CONTROL);
  const response = new Response(null, { headers });
  const stream = ReadableStream.from(sent(ctx, open, Holes.read(holes), values, draw));
  retyped<Response, Answer>(response).body$ = new Body(null, stream);
  return response;
}
