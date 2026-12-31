import type { Ctx } from "rt:http";

import { people } from "../people.server.ts";

/** The URL of the function. */
export function GET(ctx: Ctx): Response {
  return ctx.text(people.url);
}
