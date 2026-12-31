import type { Ctx } from "rt:http";
import { getProjectsIdTasksTitle } from "../../../../app.ts";

export function GET(ctx: Ctx<{ id: string; title: string }>): Promise<Response> {
  return getProjectsIdTasksTitle(ctx);
}
