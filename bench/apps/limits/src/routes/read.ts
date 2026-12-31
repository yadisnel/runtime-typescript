// Reads a large file and says how long it is.
import { env } from "rt:config";
import { readFile } from "rt:fs";
import type { Ctx } from "rt:http";

const large = env.require("LARGE");

export async function GET(ctx: Ctx): Promise<Response> {
  const bytes = await readFile(large);
  return ctx.text(`${bytes.length}`);
}
