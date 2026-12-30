import type { Ctx } from "rt:http";

export function GET(ctx: Ctx<{ splat: string[] }>) {
  return new Response(ctx.params.splat.join("/"));
}
