// What answers the requests of `fetch` in a test in place of the servers (055 FR-004). `rt:test` puts its transport here.
import type { Transport } from "./fetch.ts";

interface Replaced {
  transport: Transport | undefined;
}

export const replaced: Replaced = { transport: undefined };
