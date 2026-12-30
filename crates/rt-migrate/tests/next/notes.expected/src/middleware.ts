import { type Ctx, middleware } from "rt:http";

async function step(ctx: Ctx, next: () => Promise<Response>): Promise<Response> {
  if (ctx.url.pathname.startsWith("/private") && ctx.cookies.get("session") === undefined) {
    return ctx.redirect("/", 307);
  }
  return next();
}

export default middleware(step);
