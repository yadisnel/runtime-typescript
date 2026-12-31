// A folder whose requests have a short body and little time.
import type { Ctx } from "rt:http";

/** Answers nobody. */
export async function GET(ctx: Ctx): Promise<Response> {
  await new Promise<void>((resolve) => ctx.signal.addEventListener("abort", () => resolve()));
  return ctx.text("late");
}

export async function POST(ctx: Ctx): Promise<Response> {
  return ctx.text(await ctx.req.text());
}
