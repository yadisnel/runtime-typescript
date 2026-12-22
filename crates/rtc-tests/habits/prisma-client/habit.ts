import { PrismaClient } from "./generated/prisma/client";
import { PrismaClient as Older } from "@prisma/client";

const prisma = new PrismaClient();
const older = new Older();

export async function users() {
  return [await prisma.user.findMany({ where: { active: true } }), await older.user.count()];
}
