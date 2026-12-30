import type { Ctx } from "rt:http";
export function GET(ctx: Ctx): Response {
  return ctx.json({ theme: ctx.cookies.get("theme") ?? "" });
}
