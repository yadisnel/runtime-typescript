import type { Ctx } from "rt:http";
import { render, renderToString } from "rt:ui";

import { Page } from "./page.tsx";
import { Streamed } from "./streamed.tsx";
import { told } from "./told.ts";

/** What the page said last. */
let seen = "";

export default {
  async fetch(request: Request, ctx: Ctx): Promise<Response> {
    if (request.url.endsWith("/seen")) {
      if (request.method === "POST") seen = await request.text();
      return new Response(seen);
    }
    if (request.url.endsWith("/told.js")) {
      return new Response(told, { headers: { "content-type": "text/javascript" } });
    }
    if (request.url.endsWith("/streamed")) {
      return render(Streamed(), { ctx });
    }
    return new Response(await renderToString(Page()), {
      headers: { "content-type": "text/html; charset=utf-8" },
    });
  },
};
