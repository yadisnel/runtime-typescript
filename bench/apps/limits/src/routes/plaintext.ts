import type { Ctx } from "rt:http";

export function GET(ctx: Ctx): Response {
  return ctx.text("Hello, World!");
}
