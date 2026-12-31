import type { Ctx } from "rt:http";
import { postAuthors } from "../../app.ts";

export function POST(ctx: Ctx): Promise<Response> {
  return postAuthors(ctx);
}
