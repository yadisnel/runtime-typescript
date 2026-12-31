// The work after an answer, the signal of a request and a time of its own. `/notes` gives what the others noted.
import { type Ctx, requestTimeout } from "rt:http";
import { Duration } from "rt:time";

import { page } from "./page.tsx";

const notes: string[] = [];
const short = requestTimeout(Duration.millis(300));

function after(millis: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, millis));
}

function noteEnd(ctx: Ctx, name: string): void {
  ctx.signal.addEventListener("abort", () => {
    notes.push(`${name}: ${ctx.signal.reason?.name ?? "nothing"}`);
  });
}

async function work(name: string, millis: number): Promise<void> {
  await after(millis);
  notes.push(name);
}

async function fail(): Promise<void> {
  await after(10);
  throw new Error("the work failed");
}

async function answer(ctx: Ctx): Promise<Response> {
  switch (ctx.url.pathname) {
    case "/work":
      noteEnd(ctx, "work");
      ctx.waitUntil(work("worked", 200));
      return ctx.text("before the work");
    case "/failed-work":
      ctx.waitUntil(fail());
      return ctx.text("before the failure");
    case "/long-work":
      noteEnd(ctx, "long work");
      ctx.waitUntil(new Promise<void>(() => {}));
      return await short.step(ctx, async () => ctx.text("before the work"));
    case "/late":
      noteEnd(ctx, "late");
      return await short.step(ctx, async () => {
        await after(900);
        return ctx.text("for nobody");
      });
    case "/left":
      noteEnd(ctx, "left");
      await after(600);
      ctx.signal.throwIfAborted();
      return ctx.text("for nobody");
    case "/page":
      noteEnd(ctx, "page");
      return page(ctx);
    default:
      return ctx.text(notes.splice(0).join(", "));
  }
}

export default {
  fetch(_request: Request, ctx: Ctx): Promise<Response> {
    return answer(ctx);
  },
};
