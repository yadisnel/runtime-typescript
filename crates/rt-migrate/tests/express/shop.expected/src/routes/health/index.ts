import type { Ctx } from "rt:http";
import { getHealth } from "../../app.ts";

export function GET(ctx: Ctx): Response {
  return getHealth(ctx);
}
