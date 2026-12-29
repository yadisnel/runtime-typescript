// The failures of a process (054 FR-009). `SIGHUP` uses all the memory of the core outside a request.
import { onReload } from "rt:http";

const STALL_MS = 400;
const kept: number[][] = [];

onReload(() => {
  while (true) {
    kept.push(new Array<number>(100_000).fill(kept.length));
  }
});

export default {
  fetch(request: Request): Response {
    if (request.url.endsWith("/stalls")) {
      const end = Date.now() + STALL_MS;
      while (Date.now() < end) {
        // The core does nothing else.
      }
    }
    return new Response("answered");
  },
};
