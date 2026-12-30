import { renderToString } from "rt:ui";

import { Page } from "./page.tsx";

/** What the page said last. */
let seen = "";

export default {
  async fetch(request: Request): Promise<Response> {
    if (request.url.endsWith("/seen")) {
      if (request.method === "POST") seen = await request.text();
      return new Response(seen);
    }
    return new Response(await renderToString(Page()), {
      headers: { "content-type": "text/html; charset=utf-8" },
    });
  },
};
