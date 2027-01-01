import type { Ctx } from "rt:http";
import { counter, type Histogram } from "rt:metrics";
const visits = counter("visits", "Visits.", { labels: ["user"] });
export function visit(ctx: Ctx, time: Histogram): void {
  const user = ctx.params.id;
  visits.inc(1, { user: ctx.params.id }); // finds lint::metric-cardinality
  visits.inc(1, { user: `u-${user}` }); // finds lint::metric-cardinality
  visits.inc(1, { user: ctx.params.id || "none" }); // finds lint::metric-cardinality
  time.observe(1, { user }); // finds lint::metric-cardinality
  time.observe(1, { path: ctx.req.url }); // finds lint::metric-cardinality
}
