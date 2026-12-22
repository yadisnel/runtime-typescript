import { authorize, policy } from "rt:auth";
import * as cache from "rt:cache";
import { draftMode } from "rt:cache";
import type { Ctx } from "rt:http";
import { get } from "rt:http";
import { turnOn } from "./server/drafts";
const site = policy<{ id: string }, string, "preview">({ preview: (user, editor) => user.id === editor });
export function GET(ctx: Ctx): string {
  draftMode(ctx).enable(); // finds lint::draft-mode-unprotected
  return "on";
}
export const preview = get("/preview", (ctx) => {
  const drafts = cache.draftMode(ctx);
  drafts.enable(); // finds lint::draft-mode-unprotected
  return "on";
});
export async function late(ctx: Ctx): Promise<void> {
  draftMode(ctx).enable(); // finds lint::draft-mode-unprotected
  await authorize(site, ctx.state.user, "preview", "editor");
}
export async function apart(ctx: Ctx): Promise<void> {
  const check = async (): Promise<void> => await authorize(site, ctx.state.user, "preview", "editor");
  ctx.waitUntil(Promise.resolve(check));
  turnOn(ctx); // finds lint::draft-mode-unprotected
}
// src/server/drafts.ts
import { draftMode } from "rt:cache";
import type { Ctx } from "rt:http";
export function turnOn(ctx: Ctx): void {
  draftMode(ctx).enable();
}
