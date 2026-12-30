import { answer } from "./answer.ts";
import "./styled.css";
import { styled, watched } from "./watched.ts";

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
    const { pathname, searchParams } = new URL(request.url);
    if (pathname === "/styled") {
      return new Response(styled(searchParams.get("sheet") ?? ""), html);
    }
    if (request.url.endsWith("/seen")) {
      if (request.method === "POST") seen = await request.text();
      return new Response(seen);
    }
    return new Response(answer);
  },
};
