import type { Ctx } from "rt:http";
import { deleteProjectsIdTasks, getProjectsIdTasks, postProjectsIdTasks } from "../../../../app.ts";

export function DELETE(ctx: Ctx<{ id: string }>): Promise<Response> {
  return deleteProjectsIdTasks(ctx);
}

export function GET(ctx: Ctx<{ id: string }>): Promise<Response> {
  return getProjectsIdTasks(ctx);
}

export function POST(ctx: Ctx<{ id: string }>): Promise<Response> {
  return postProjectsIdTasks(ctx);
}
