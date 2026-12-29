// The metrics of the program, as a text of Prometheus.
import type { Ctx } from "rt:http";
import { metrics } from "rt:metrics";

export async function GET(ctx: Ctx): Promise<Response> {
  return ctx.text(await metrics.collect());
}
