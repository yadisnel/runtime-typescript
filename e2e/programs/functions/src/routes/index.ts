import { type Ctx, csrfToken } from "rt:http";

import { count, like, told } from "../likes.server.ts";

/** The URLs of the functions, the token of the browser and who the task told, one in each line. */
export function GET(ctx: Ctx): Response {
  return ctx.text([count.url, like.url, csrfToken(ctx), told()].join("\n"));
}
