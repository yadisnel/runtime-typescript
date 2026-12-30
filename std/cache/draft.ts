// `draftMode`: a sealed cookie with which the requests of an editor go around every cache.
import { programSealer } from "../auth/program_sealer.ts";
import { TaskLocal } from "../core/task_local.ts";
import type { Ctx } from "../web/context.ts";
import { drafts } from "../web/drafts.ts";
import { beginPath } from "./paths.ts";

const COOKIE = "__Host-rt-draft";
/** What the cookie says, which nobody writes without the secret. */
const ON = "draft";
const sealer = programSealer("draft");
const drafting = new TaskLocal<boolean>();

/** Whether a request sees the drafts, and how to change it. */
export interface DraftMode {
  readonly isEnabled: boolean;
  /** The browser of the request sees the drafts from its next request on, until it closes. */
  enable(): void;
  disable(): void;
}

function isDraft(ctx: Ctx): boolean {
  const sealed = ctx.cookies.get(COOKIE);
  return sealed !== undefined && sealer().open(sealed)?.text === ON;
}

/** Whether the running code answers a request in draft mode. */
export function isDrafting(): boolean {
  return drafting.value === true;
}

/**
 * Lets an editor see what is not published yet, without the cache.
 * @example
 * ```ts
 * import type { Ctx } from "rt:http";
 * function enable(ctx: Ctx): void {
 *   draftMode(ctx).enable();
 * }
 * ```
 */
export function draftMode(ctx: Ctx): DraftMode {
  return {
    isEnabled: isDraft(ctx),
    enable: () => ctx.cookies.set(COOKIE, sealer().seal(ON)),
    disable: () => ctx.cookies.delete(COOKIE),
  };
}

drafts.isOn = isDrafting;
drafts.begin = (ctx) => {
  // Most requests have no such cookie, and their cookies stay unread.
  const isOn = (ctx.headers.get("cookie") ?? "").includes(COOKIE) && isDraft(ctx);
  // One in draft mode takes no result at all.
  return isOn ? drafting.begin(true) : beginPath(ctx);
};
