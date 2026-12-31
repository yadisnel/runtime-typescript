// @arg: a.test.ts
// @arg: 0
// @exits: 0
// The answers that come in parts end with the server of the test: their source stops, and they leave no timer.

import { type Ctx } from "rt:http";
import { sse } from "rt:sse";
import { expect, test, testServer } from "rt:test";
import { host } from "rt:test/host";
import { file, main } from "rt:test/runner";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const notes: string[] = [];

/** It ends when nobody reads it, and it says so after a while. */
async function* ticks(ctx: Ctx): AsyncGenerator<string> {
  try {
    yield "one";
    await new Promise<void>((resolve) => ctx.signal.addEventListener("abort", () => resolve()));
  } finally {
    await sleep(Duration.millis(5));
    notes.push("the source ended");
  }
}

/** It waits for something that never comes, as who listens to a channel does. */
async function* silence(): AsyncGenerator<string> {
  yield "one";
  await new Promise<void>(() => {});
}

/** It fails with the reason of its request, as what waits for another service does. */
async function asked(ctx: Ctx): Promise<void> {
  await new Promise<void>((_, reject) =>
    ctx.signal.addEventListener("abort", () => reject(ctx.signal.reason)));
}

async function* asking(ctx: Ctx): AsyncGenerator<string> {
  ctx.waitUntil(asked(ctx));
  yield "one";
  await asked(ctx);
}

function eventsOf(ctx: Ctx): AsyncGenerator<string> {
  if (ctx.url.pathname === "/asking") {
    return asking(ctx);
  }
  return ctx.url.pathname === "/ticks" ? ticks(ctx) : silence();
}

export async function run(): Promise<string> {
  host(() => ({
    async fetch(_: Request, ctx: Ctx): Promise<Response> {
      return sse(ctx, eventsOf(ctx));
    },
  }));
  file("a.test.ts");
  test("somebody reads the events", async () => {
    const server = await testServer();
    for (const path of ["/ticks", "/silence"]) {
      const reader = (await server.fetch(path)).body?.getReader();
      expect(new TextDecoder().decode((await reader?.read())?.value)).toBe("data: one\n\n");
    }
    await server.close();
    expect(notes.join()).toBe("the source ended");
  });
  test("who reads knows that they ended", async () => {
    const server = await testServer();
    const answer = await server.fetch("/silence");
    const text = answer.text();
    await sleep(Duration.millis(5));
    await server.close();
    expect(await text).toBe("data: one\n\n");
  });
  test("what ends for its client writes no error", async () => {
    const server = await testServer();
    const reader = (await server.fetch("/asking")).body?.getReader();
    await reader?.read();
    await server.close();
  });
  test("nobody reads the events", async () => {
    const server = await testServer();
    await server.fetch("/silence");
    await server.fetch("/silence", { method: "HEAD" });
    await server.close();
  });
  await main();
  return "";
}
