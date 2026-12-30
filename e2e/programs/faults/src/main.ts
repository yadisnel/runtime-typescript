// The failures of a process (054 FR-009). `SIGHUP` uses all the memory of the core outside a request, and `/fills` in one.
import { onReload } from "rt:http";

const STALL_MS = 400;
const kept: number[][] = [];

function fill(into: number[][]): never {
  while (true) {
    into.push(new Array<number>(100_000).fill(into.length));
  }
}

onReload(() => {
  fill(kept);
});

export default {
  fetch(request: Request): Response {
    if (request.url.endsWith("/stalls")) {
      const end = Date.now() + STALL_MS;
      while (Date.now() < end) {
        // The core does nothing else.
      }
    }
    if (request.url.endsWith("/fills")) {
      fill([]);
    }
    return new Response("answered");
  },
};
