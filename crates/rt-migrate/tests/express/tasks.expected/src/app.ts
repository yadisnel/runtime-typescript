import type { Ctx } from "rt:http";
import { addProject, addTask, byTitle, clean, end, open } from "./tasks.ts";

export async function postProjects(ctx: Ctx): Promise<Response> {
  const { name } = await ctx.body<{ name: string }>();
  return ctx.json(await addProject(name), { status: 201 });
}

export async function getProjectsIdTasks(ctx: Ctx<{ id: string }>): Promise<Response> {
  return ctx.json(await open(Number(ctx.params.id), String((ctx.url.searchParams.get("text") ?? undefined) ?? "")));
}

export async function postProjectsIdTasks(ctx: Ctx<{ id: string }>): Promise<Response> {
  const { title, points, note } = await ctx.body<{ title: string; points: number; note: string | null }>();
  const task = await addTask(Number(ctx.params.id), { title, points, note });
  return ctx.json({ title: task.title, points: task.points, isDone: task.isDone }, { status: 201 });
}

export async function getProjectsIdTasksTitle(ctx: Ctx<{ id: string; title: string }>): Promise<Response> {
  const task = await byTitle(Number(ctx.params.id), ctx.params.title);
  if (task === null) {
    return ctx.json({ error: "there is no such task" }, { status: 404 });
  }
  return ctx.json({ title: task.title, points: task.points, note: task.note, isDone: task.isDone });
}

export async function postProjectsIdTasksTitleEnd(ctx: Ctx<{ id: string; title: string }>): Promise<Response> {
  return ctx.json({ left: await end(Number(ctx.params.id), ctx.params.title) });
}

export async function deleteProjectsIdTasks(ctx: Ctx<{ id: string }>): Promise<Response> {
  return ctx.json({ gone: await clean(Number(ctx.params.id)) });
}
