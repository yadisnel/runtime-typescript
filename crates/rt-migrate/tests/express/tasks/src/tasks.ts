import type { Project, Task } from "@prisma/client";
import { prisma } from "./db";

export interface NewTask {
  title: string;
  points: number;
  note: string | null;
}

/** The tasks of a project that are to do, those of more points first. */
export async function open(projectId: number, text: string) {
  return prisma.task.findMany({
    where: { projectId, isDone: false, OR: [{ title: { contains: text } }, { note: { startsWith: text } }] },
    orderBy: [{ points: "desc" }, { title: "asc" }],
    take: 50,
    select: { title: true, points: true, note: true },
  });
}

export async function byTitle(projectId: number, title: string): Promise<Task | null> {
  return prisma.task.findUnique({ where: { projectId_title: { projectId, title } } });
}

export async function addProject(name: string): Promise<Project> {
  return prisma.project.create({ data: { name } });
}

export async function addTask(projectId: number, task: NewTask): Promise<Task> {
  return prisma.task.create({ data: { projectId, title: task.title, points: task.points, note: task.note } });
}

/** Ends a task, and says how many of its project are left. */
export async function end(projectId: number, title: string): Promise<number> {
  return await prisma.$transaction(async (tx) => {
    await tx.task.update({
      where: { projectId_title: { projectId, title } },
      data: { isDone: true, points: { increment: 1 } },
    });
    return await tx.task.count({ where: { projectId, NOT: { isDone: true } } });
  });
}

export async function clean(projectId: number): Promise<number> {
  const gone = await prisma.task.deleteMany({ where: { projectId, isDone: true } });
  return gone.count;
}
