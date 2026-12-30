// What makes the span of each request (053 FR-004, FR-008). `rt:trace`, which an application has unless
// `observability.traces` is off, puts its function here.
import type { Ctx } from "./context.ts";
import type { Served } from "./served.ts";

interface Traced {
  /**
   * Begins the span of the code that runs, and of what goes on after each `await` of it, which answers the request. It gives
   * what ends the span, or `undefined` when nobody would get it. It does not take the code as a function: the compiler
   * would not know that only a request calls it, and what the code makes would not be in the arena of the request alone.
   */
  begin: ((ctx: Ctx, served: Served) => (() => void) | undefined) | undefined;
}

export const traced: Traced = { begin: undefined };
