import type { Ctx } from "rt:http";
export function loader(ctx: Ctx): Response {
  return ctx.redirect("/books");
}
