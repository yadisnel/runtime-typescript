import { session } from "rt:auth";
import type { Ctx } from "rt:http";
import { action, query } from "rt:http";
import * as http from "rt:http";
import { currentUser } from "./server/user";
const sessions = session<{ id: string }>({ secret: ["a", "b"].join("-") });
export const a = action((ctx, id: string) => id + (ctx.state.user?.id ?? "")); // finds lint::unauthorized-action
export const b = query(async (ctx, _id: string) => {
  return await sessions.read(ctx); // finds lint::unauthorized-action
});
export const c = http.action((ctx, _id: string) => ctx.auth.require().id); // finds lint::unauthorized-action
export const d = action((ctx, _id: string) => currentUser(ctx)); // finds lint::unauthorized-action
function removeNote(ctx: Ctx, id: string): string {
  const { user } = ctx.state; // finds lint::unauthorized-action
  return id + (user?.id ?? "");
}
export const e = action(removeNote);
// src/server/user.ts
import type { Ctx } from "rt:http";
export function currentUser(ctx: Ctx): string {
  return ctx.state.session?.id ?? "";
}
