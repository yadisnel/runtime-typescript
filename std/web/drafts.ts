// The requests of an editor who sees what is not published (066 FR-009). `rt:cache` puts its function here when the
// program uses it.
import type { Ctx } from "./context.ts";

interface Drafts {
  /** Runs `work`, which answers the request, with the caches off when the request is in draft mode. */
  run: ((ctx: Ctx, work: () => Promise<void>) => Promise<void>) | undefined;
}

export const drafts: Drafts = { run: undefined };
