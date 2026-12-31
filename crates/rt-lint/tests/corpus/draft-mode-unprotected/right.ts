import { authorize, passkey, type Passkeys, policy, session } from "rt:auth";
import type { AuthenticationResponseJSON, StoredCredential } from "rt:auth";
import { draftMode } from "rt:cache";
import { hmac } from "rt:crypto";
import type { Ctx } from "rt:http";
import { turnOn } from "./server/drafts";
const site = policy({ preview: (user: { id: string }, editor: string) => user.id === editor });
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
const people = session<{ id: string }>({ secret: "a secret of the tests" });
const passkeys = passkey.server({ origin: "https://shop.example", session: people });
export async function shown(ctx: Ctx, answer: AuthenticationResponseJSON, known: StoredCredential): Promise<void> {
  await passkeys.verifyAuthentication(ctx, answer, known);
  turnOn(ctx);
}
export async function shownTo(site: Passkeys, ctx: Ctx, answer: AuthenticationResponseJSON): Promise<void> {
  await site.verifyAuthentication(ctx, answer, undefined);
  turnOn(ctx);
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
