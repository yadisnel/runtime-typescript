// The service worker of a site whose first layout has `serviceWorker`: what the module of the application, which the
// compiler writes, calls for its address, and the script with which each page starts it. The build writes the worker, whose
// code is `client/sw.ts`, among the pages that it makes.
// @internal

import { retyped } from "../lang/native.ts";
import type { Ctx } from "../web/context.ts";
import { HttpError } from "../web/http_error.ts";
import { Response as Answer } from "../web/response.ts";
import { currentPage } from "../web/still_calls.ts";
import { BASE_PATH, type RoutePath } from "./routes.ts";

/** Where the worker is, from which it takes care of every page of the site. `rtc-resolve` has the same one. */
const PATH = "/sw.js";
const NOT_FOUND = 404;

/** The rules of a layout. */
export interface ServiceWorker {
  /** Whether the browser keeps the scripts, the styles and the fonts, those and the pages of the build, or nothing. */
  readonly precache: "assets" | "pages" | "none";
  /** The page of the build that a browser without a network shows in the place of one that it does not have. */
  readonly offline?: RoutePath;
}

let isOn = false;

/** The handler of the worker with those rules. */
export function worker({ precache, offline }: ServiceWorker): (ctx: Ctx) => Promise<Response> {
  isOn = precache !== "none" || offline !== undefined;
  return async (ctx) => {
    const page = currentPage(ctx.served$, PATH);
    if (page === undefined) {
      throw new HttpError(NOT_FOUND, "Not found");
    }
    const headers = {
      "cache-control": "no-cache",
      "content-type": "text/javascript; charset=utf-8",
    };
    const response = new Response(null, { headers });
    retyped<Response, Answer>(response).body$ = page.body;
    return response;
  };
}

/** The script of a page that starts the worker once the page has loaded; nothing for a part of a page. */
export function registration(ctx: Ctx): string {
  if (!isOn || ctx.segments$.length > 0) {
    return "";
  }
  const nonce = ctx.cspNonce === "" ? "" : ` nonce="${ctx.cspNonce}"`;
  return `<script${nonce}>addEventListener("load",()=>{navigator.serviceWorker?.register("${BASE_PATH}${PATH}")` +
    `.catch(console.warn)})</script>`;
}
