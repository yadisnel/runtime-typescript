// The requests of an editor who sees what is not published (066 FR-009). `rt:cache` puts its function here when the
// program uses it.
import type { Ctx } from "./context.ts";

interface Drafts {
  /**
   * Turns the caches off for the code that runs when the request is in draft mode, and gives what turns them on again. As in
   * `traced.ts`, it does not take the code as a function.
   */
  begin: ((ctx: Ctx) => (() => void) | undefined) | undefined;
}

export const drafts: Drafts = { begin: undefined };
