import type { Ctx } from "rt:http";

export function GET(ctx: Ctx<{ id: string }>): Response {
  return ctx.text(ctx.params.id);
}
