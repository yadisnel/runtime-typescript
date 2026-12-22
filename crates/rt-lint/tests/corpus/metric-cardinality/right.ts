import type { Ctx } from "rt:http";
import { counter } from "rt:metrics";
const visits = counter("visits", "Visits.", { labels: ["method"] });
const other = { inc: (_by: number, _of: { user: string }): void => undefined };
export function visit(ctx: Ctx): void {
  visits.inc(1, { method: ctx.method });
  visits.inc(1, { method: ctx.req.method === "GET" ? "read" : "write" });
  visits.inc();
  other.inc(1, { user: ctx.params.id });
}
