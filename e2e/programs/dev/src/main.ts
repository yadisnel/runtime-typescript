import { answer } from "./answer.ts";
import { watched } from "./watched.ts";

const html = { headers: { "content-type": "text/html" } };
/** What the watched page said last. */
let seen = "";

export default {
  async fetch(request: Request): Promise<Response> {
    if (request.url.endsWith("/page")) {
      return new Response("<body>page</body>", html);
    }
    if (request.url.endsWith("/watched")) {
      return new Response(watched, html);
    }
    if (request.url.endsWith("/seen")) {
      if (request.method === "POST") seen = await request.text();
      return new Response(seen);
    }
    return new Response(answer);
  },
};
