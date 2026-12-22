import { authorize, session } from "rt:auth";
import type { Ctx } from "rt:http";
import { action, query } from "rt:http";
import { notes, remover } from "./server/policy";
const sessions = session<{ id: string }>({ secret: ["a", "b"].join("-") });
export const a = action(async (ctx, id: string) => {
  await authorize(notes, ctx.state.user, "remove", id);
  return id;
});
export const b = action(async (ctx, id: string) => {
  const user = await remover(ctx, id);
  return user;
});
export const c = query((ctx, id: string) => id + ctx.state.theme);
export const d = action(async (ctx, id: string) => {
  await sessions.write(ctx, { id });
});
export function page(ctx: Ctx): string {
  return ctx.state.user?.id ?? "";
}
// src/server/policy.ts
import { authorize, policy } from "rt:auth";
import type { Ctx } from "rt:http";
export const notes = policy<{ id: string }, string, "remove">({ remove: (user, owner) => user.id === owner });
export const remover = async (ctx: Ctx, id: string): Promise<string> => {
  await authorize(notes, ctx.state.user, "remove", id);
  return id;
};
