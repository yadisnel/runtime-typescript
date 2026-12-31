import type { Project, Task } from "./db.ts";
import { prisma } from "./db.ts";

export interface NewTask {
  title: string;
  points: number;
  note: string | null;
}

/** The tasks of a project that are to do, those of more points first. */
export async function open(projectId: number, text: string) {
  return await prisma.sql<{ title: string; points: number; note: string | null }>`select "title", "points", "note" from "tasks" where "project_id" = ${projectId} and "is_done" = ${false} and ("title" like ${`%${text}%`} or "note" like ${`${text}%`}) order by "points" desc, "title" limit 50`;
}

export async function byTitle(projectId: number, title: string): Promise<Task | null> {
  return (await prisma.sql<Task>`select "id", "title", "points", "is_done" as "isDone", "note", "project_id" as "projectId" from "tasks" where "project_id" = ${projectId} and "title" = ${title}`.maybeOne()) ?? null;
}

export async function addProject(name: string): Promise<Project> {
  return await prisma.sql<Project>`insert into "Project" ("name") values (${name}) returning "id", "name"`.one();
}

export async function addTask(projectId: number, task: NewTask): Promise<Task> {
  return await prisma.sql<Task>`insert into "tasks" ("id", "title", "points", "note", "project_id") values (${crypto.randomUUID()}, ${task.title}, ${task.points}, ${task.note}, ${projectId}) returning "id", "title", "points", "is_done" as "isDone", "note", "project_id" as "projectId"`.one();
}

/** Ends a task, and says how many of its project are left. */
export async function end(projectId: number, title: string): Promise<number> {
  return await prisma.transaction(async (tx) => {
    await tx.sql<{ id: string }>`update "tasks" set "is_done" = ${true}, "points" = "points" + ${1} where "project_id" = ${projectId} and "title" = ${title} returning "id"`.one();
    return (await tx.sql<{ count: number }>`select count(*) as "count" from "tasks" where "project_id" = ${projectId} and not ("is_done" = ${true})`.one()).count;
  });
}

export async function clean(projectId: number): Promise<number> {
  const gone = { count: Number((await prisma.sql`delete from "tasks" where "project_id" = ${projectId} and "is_done" = ${true}`.exec()).rowsAffected) };
  return gone.count;
}
