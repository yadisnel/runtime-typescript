// A folder that pages of another origin read, compressed.
import type { Ctx } from "rt:http";

export function GET(ctx: Ctx): Response {
  return ctx.text("shared ".repeat(ctx.url.searchParams.has("short") ? 1 : 1000));
}
