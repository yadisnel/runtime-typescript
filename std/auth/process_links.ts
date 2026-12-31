// The magic links and the questions of the passkeys of a program that gives them no store: they wait in the memory of
// the first core, whatever core answers each request.
import { submitTo } from "../core/smp.ts";
import type { Duration } from "../time/duration.ts";
import type { LinkStore } from "./link_store.ts";

interface Kept {
  readonly record: string;
  readonly until: number;
}

const CORE = 0;
/** Anybody may ask for one, so there is a limit for each use. Above it the ones that have waited longest are lost. */
const MOST_RECORDS = 100_000;

/** The records of each use, those that were asked for first before the others. */
const uses = new Map<string, Map<string, Kept>>();

function recordsOf(use: string): Map<string, Kept> {
  const records = uses.get(use) ?? new Map<string, Kept>();
  uses.set(use, records);
  return records;
}

function keep(use: string, name: string, kept: Kept): void {
  const now = Date.now();
  const records = recordsOf(use);
  records.delete(name);
  for (const [first, { until }] of records) {
    if (until > now && records.size < MOST_RECORDS) {
      break;
    }
    records.delete(first);
  }
  records.set(name, kept);
}

function taken(use: string, name: string): string | null {
  const records = recordsOf(use);
  const kept = records.get(name);
  records.delete(name);
  return kept !== undefined && kept.until > Date.now() ? kept.record : null;
}

class ProcessRecords implements LinkStore {
  readonly #use: string;

  constructor(use: string) {
    this.#use = use;
  }

  async save(name: string, record: string, ttl: Duration): Promise<void> {
    const use = this.#use;
    const until = Date.now() + ttl.totalMillis();
    await submitTo(CORE, () => keep(use, name, { record, until }));
  }

  async take(name: string): Promise<string | null> {
    const use = this.#use;
    return await submitTo(CORE, () => taken(use, name));
  }
}

/** The records of `use` in the memory of the process, apart from those of the other uses. */
export function processRecords(use: string): LinkStore {
  return new ProcessRecords(use);
}

export const processLinks: LinkStore = processRecords("link");
