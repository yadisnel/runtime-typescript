// The server of a test waits for the requests that have no answer yet, and the code of one that is late knows that its
// client has left.

import { type Ctx } from "rt:http";
import { testServer } from "rt:test";
import { host } from "rt:test/host";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const said: string[] = [];

async function late(signal: AbortSignal): Promise<void> {
  const { promise, resolve } = Promise.withResolvers<void>();
  signal.addEventListener("abort", () => resolve());
  await promise;
}

export async function run(): Promise<string> {
  host(() => ({
    async fetch(request: Request, ctx: Ctx): Promise<Response> {
      const { pathname } = new URL(request.url);
      if (pathname === "/brief") {
        await sleep(Duration.millis(40));
      } else {
        await late(ctx.signal);
      }
      said.push(`${pathname} ends`);
      return ctx.text(pathname);
    },
  }));
  for (const path of ["/brief", "/late"]) {
    const server = await testServer();
    const answer = server.fetch(path);
    await server.close();
    said.push("closed");
    said.push(`${await (await answer).text()} is answered`);
  }
  return said.join("\n");
}
