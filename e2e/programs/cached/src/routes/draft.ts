import { draftMode } from "rt:cache";
import { constantTimeEqual } from "rt:crypto";
import type { Ctx } from "rt:http";

/** What the page where the texts are written sends. */
const SECRET = "a secret of the editor";

/** The browser of the request sees what is not published. */
export function GET(ctx: Ctx): Response {
  if (!constantTimeEqual(ctx.url.searchParams.get("secret") ?? "", SECRET)) {
    return ctx.text("no", { status: 401 });
  }
  draftMode(ctx).enable();
  return ctx.text("on");
}
