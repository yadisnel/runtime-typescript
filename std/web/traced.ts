// What makes the span of each request (053 FR-004, FR-008). `rt:trace`, which an application has unless
// `observability.traces` is off, puts its function here.
import type { Ctx } from "./context.ts";
import type { Served } from "./served.ts";

interface Traced {
  /** Runs `work`, which answers the request, in a span of its own. It does not fail. */
  run: ((ctx: Ctx, served: Served, work: () => Promise<void>) => Promise<void>) | undefined;
}

export const traced: Traced = { run: undefined };
