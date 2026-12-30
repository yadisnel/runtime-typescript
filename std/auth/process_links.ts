// The magic links of a program that gives them no store (047 FR-009): they wait in the memory of the first core, whatever core
// answers each request.
import { submitTo } from "../core/smp.ts";
import type { Duration } from "../time/duration.ts";
import type { LinkStore } from "./link_store.ts";

interface Kept {
  readonly record: string;
  readonly until: number;
}

const CORE = 0;
/** Anybody may ask for a link, so there is a limit. Above it the ones that have waited longest are lost. */
const MOST_LINKS = 100_000;

/** Those that end first are the first, because all of them last the same. */
const links = new Map<string, Kept>();

function keep(name: string, kept: Kept): void {
  const now = Date.now();
  for (const [first, { until }] of links) {
    if (until > now && links.size < MOST_LINKS) {
      break;
    }
    links.delete(first);
  }
  links.set(name, kept);
}

function taken(name: string): string | null {
  const kept = links.get(name);
  links.delete(name);
  return kept !== undefined && kept.until > Date.now() ? kept.record : null;
}

export const processLinks: LinkStore = {
  async save(name: string, record: string, ttl: Duration): Promise<void> {
    const until = Date.now() + ttl.totalMillis();
    await submitTo(CORE, () => keep(name, { record, until }));
  },
  async take(name: string): Promise<string | null> {
    return await submitTo(CORE, () => taken(name));
  },
};
