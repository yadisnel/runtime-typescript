import { authorize, policy } from "rt:auth";
import { draftMode } from "rt:cache";
import { hmac } from "rt:crypto";
import type { Ctx } from "rt:http";
import { turnOn } from "./server/drafts";
const site = policy<{ id: string }, string, "preview">({ preview: (user, editor) => user.id === editor });
export async function GET(ctx: Ctx): Promise<string> {
  await authorize(site, ctx.state.user, "preview", "editor");
  draftMode(ctx).enable();
  return "on";
}
export function signed(ctx: Ctx, key: Uint8Array, mac: Uint8Array): void {
  if (hmac.verify("sha256", key, ctx.req.url, mac)) {
    turnOn(ctx);
  }
}
export function off(ctx: Ctx): boolean {
  draftMode(ctx).disable();
  return draftMode(ctx).isEnabled;
}
// src/server/drafts.ts
import { draftMode } from "rt:cache";
import type { Ctx } from "rt:http";
export function turnOn(ctx: Ctx): void {
  draftMode(ctx).enable();
}
