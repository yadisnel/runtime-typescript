// The work after an answer, the signal of a request and a time of its own. `/notes` gives what the others noted.
import { LruCache } from "rt:cache";
import { env } from "rt:config";
import { type Ctx, requestTimeout } from "rt:http";
import { redis } from "rt:redis";
import { Duration } from "rt:time";

import { page } from "./page.tsx";

const notes: string[] = [];
const short = requestTimeout(Duration.millis(300));

const store = redis.connect(env.get("STORE") ?? "redis://127.0.0.1:6379");
const kept = new LruCache<string, string>({});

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
    case "/shared":
      return ctx.text(await kept.getOrLoad("one", async () => await store.get("one") ?? "nothing"));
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
