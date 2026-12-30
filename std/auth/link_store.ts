// What a server keeps of the magic links (047 FR-009).
import type { Duration } from "../time/duration.ts";

/** Where the server keeps the links that wait for their click. */
export interface LinkStore {
  save(name: string, record: string, ttl: Duration): Promise<void>;
  /** The record named `name`, which is no longer there afterwards. Of two that ask at once only one has it. */
  take(name: string): Promise<string | null>;
}
