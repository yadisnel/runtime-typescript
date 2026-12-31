import { draftMode } from "rt:cache";
import type { Ctx } from "rt:http";

/** The browser of the request sees what is not published. */
export function GET(ctx: Ctx): Response {
  draftMode(ctx).enable();
  return ctx.text("on");
}
