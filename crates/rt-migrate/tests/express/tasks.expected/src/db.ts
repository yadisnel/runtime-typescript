import { useDatabase } from "rt:sql";
import { sqlite } from "rt:sqlite";

export interface Project {
  id: number;
  name: string;
}

export interface Task {
  id: string;
  title: string;
  points: number;
  isDone: boolean;
  note: string | null;
  projectId: number;
}

export const prisma = sqlite.open("tasks.db");
useDatabase(prisma);
