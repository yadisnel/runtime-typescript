// A program that puts what a request gives where an attack would go, with the usual settings of rt (056 FR-002).
import type { Ctx } from "rt:http";
import { escapeHtml } from "rt:text";

function answer(ctx: Ctx): Response {
  const given = ctx.url.searchParams.get("given") ?? "";
  switch (ctx.url.pathname) {
    case "/page":
      return ctx.html(`<p title="${escapeHtml(given)}">${escapeHtml(given)}</p>`);
    case "/go":
      return ctx.redirect(given);
    case "/header":
      return ctx.text("", { headers: { "x-given": given } });
    case "/session":
      ctx.cookies.set("session", given);
      return ctx.text("");
    default:
      return ctx.notFound();
  }
}

export default {
  async fetch(request: Request, ctx: Ctx): Promise<Response> {
    if (request.method === "POST") {
      return ctx.text(await request.text());
    }
    return answer(ctx);
  },
};
