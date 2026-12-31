import type { Ctx } from "rt:http";
import { postProjectsIdTasksTitleEnd } from "../../../../../../app.ts";

export function POST(ctx: Ctx<{ id: string; title: string }>): Promise<Response> {
  return postProjectsIdTasksTitleEnd(ctx);
}
