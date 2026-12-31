// The tasks when the test server closes: one that fails is not tried again, one that waits for its time starts, and the
// next server has all of its attempts and its delays.

import { type Ctx, onStop, task } from "rt:http";
import { testServer } from "rt:test";
import { host } from "rt:test/host";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const lines: string[] = [];
let attempts = 0;

const mail = task(
  async (to: string) => {
    attempts += 1;
    throw new Error(`the server of the mail of ${to} is away`);
  },
  { backoff: Duration.hours(1) },
);
const again = task(
  async (_: string) => {
    attempts += 1;
    throw new Error("not yet");
  },
  { retries: 1, backoff: Duration.millis(1) },
);
const later = task(async (name: string) => {
  lines.push(`${name} runs`);
});

export async function run(): Promise<string> {
  host(() => ({
    async fetch(_: Request, ctx: Ctx): Promise<Response> {
      const name = ctx.url.pathname.slice(1);
      if (name === "again") {
        await again.enqueue(name);
        return ctx.text("left");
      }
      await mail.enqueue(name);
      await later.enqueue(name, { delay: Duration.hours(1) });
      return ctx.text("left");
    },
  }));
  onStop(() => {
    lines.push(`the hooks run after ${attempts} attempts`);
  });
  for (const name of ["ana", "eva"]) {
    const server = await testServer();
    await server.fetch(`/${name}`);
    // The first attempt fails, and the next one is an hour away.
    await sleep(Duration.millis(5));
    lines.push(`${name} closes`);
    await server.close();
  }
  const server = await testServer();
  await server.fetch("/again");
  await sleep(Duration.millis(50));
  lines.push(`${attempts} attempts before it closes`);
  await server.close();
  return lines.join("\n");
}
