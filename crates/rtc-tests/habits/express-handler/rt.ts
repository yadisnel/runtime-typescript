import type { Ctx } from "rt:http";

export function show(ctx: Ctx<{ id: string }>): Response {
  return ctx.json({ id: ctx.params.id });
}

export const list = (ctx: Ctx): Response => ctx.text("[]");
