import type { Ctx } from "rt:http";
import { postProjects } from "../../app.ts";

export function POST(ctx: Ctx): Promise<Response> {
  return postProjects(ctx);
}
