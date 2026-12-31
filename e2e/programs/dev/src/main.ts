import { renderToString } from "rt:ui";

import { answer } from "./answer.ts";
import { Counted } from "./counted.tsx";
import logo from "./logo.png";
import "./styled.css";
import { scripts, styled, watched } from "./watched.ts";

const html = { headers: { "content-type": "text/html" } };
/** A page whose length nobody knows when it starts. */
function streamed(): Response {
  const encoder = new TextEncoder();
  const body = new ReadableStream<Uint8Array>({
    start(controller) {
      controller.enqueue(encoder.encode("<body>"));
      controller.enqueue(encoder.encode("streamed</body>"));
      controller.close();
    },
  });
  return new Response(body, html);
}

/** What the watched page said last. */
let seen = "";

export default {
  async fetch(request: Request): Promise<Response> {
    if (request.url.endsWith("/page")) {
      return new Response("<body>page</body>", html);
    }
    if (request.url.endsWith("/streamed")) {
      return streamed();
    }
    if (request.url.endsWith("/watched")) {
      return new Response(watched, html);
    }
    const { pathname, searchParams } = new URL(request.url);
    const script = scripts.get(pathname);
    if (script !== undefined) {
      return new Response(script, { headers: { "content-type": "text/javascript" } });
    }
    if (pathname === "/styled") {
      return new Response(styled(searchParams.get("sheet") ?? ""), html);
    }
    if (pathname === "/counted") {
      return new Response(await renderToString(Counted()), html);
    }
    if (pathname === "/logo") {
      return new Response(`${logo.url} ${logo.sources.length}`);
    }
    if (request.url.endsWith("/seen")) {
      if (request.method === "POST") seen = await request.text();
      return new Response(seen);
    }
    return new Response(answer);
  },
};
