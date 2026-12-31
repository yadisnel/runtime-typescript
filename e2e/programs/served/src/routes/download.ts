import { env } from "rt:config";
import type { Ctx } from "rt:http";

export async function GET(ctx: Ctx): Promise<Response> {
  return await ctx.file(`${env.require("FILES")}/letters.txt`, { download: "año.txt" });
}
