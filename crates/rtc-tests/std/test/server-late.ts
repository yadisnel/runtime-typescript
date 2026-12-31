// @arg: a.test.ts
// @arg: 0
// @exits: 1
// A test that ends by its time, with something in its server that never ends, leaves nothing open for the next one.

import { type Ctx, onStop } from "rt:http";
import { expect, test, testServer } from "rt:test";
import { host } from "rt:test/host";
import { file, main } from "rt:test/runner";
import { Duration } from "rt:time";

const SHORT = { timeout: Duration.millis(50) };
let isStuck = false;

async function never(): Promise<void> {
  await new Promise<void>(() => {});
}

export async function run(): Promise<string> {
  host(() => ({
    async fetch(_: Request, ctx: Ctx): Promise<Response> {
      ctx.waitUntil(never());
      return ctx.text("answered");
    },
  }));
  onStop(async () => {
    if (isStuck) {
      isStuck = false;
      await never();
    }
  });
  file("a.test.ts");
  test(
    "its request does not end",
    async () => {
      const server = await testServer();
      await server.fetch("/");
      await server.close();
    },
    SHORT,
  );
  test(
    "its hook does not end",
    async () => {
      isStuck = true;
      await testServer();
      await never();
    },
    SHORT,
  );
  test("opens another one", async () => {
    const server = await testServer();
    expect(isStuck).toBe(false);
    await server.close();
  });
  await main();
  return "";
}
