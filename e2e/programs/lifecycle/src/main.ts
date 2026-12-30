// The life cycle of a process (054): a start that takes a while, requests that take longer than others, and hooks that
// say what they do to the log.
import { onReload, onStart, onStop } from "rt:http";

const START_MS = 400;
const SLOW_MS = 700;

function after(millis: number): Promise<void> {
  return new Promise<void>((resolve) => {
    setTimeout(resolve, millis);
  });
}

let started = "no";

onStart(async (core) => {
  await after(START_MS);
  started = `core ${core}`;
});
onStop(() => console.error("stopped first hook"));
onStop((core) => console.error(`stopped core ${core}`));
onReload(() => console.error("reloaded"));

export default {
  async fetch(request: Request): Promise<Response> {
    const { pathname } = new URL(request.url);
    if (pathname === "/slow") {
      await after(SLOW_MS);
    }
    if (pathname === "/never") {
      await new Promise<void>(() => {});
    }
    if (pathname === "/fails-at-the-end") {
      onStop(() => {
        throw new RangeError("the last hook");
      });
    }
    if (pathname === "/hangs-at-the-end") {
      onStop(() => new Promise<void>(() => {}));
    }
    return new Response(started);
  },
};
