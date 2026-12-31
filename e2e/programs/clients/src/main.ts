// The clients of the standard library against the servers of a test. `PART` says what the program does, and other variables
// where the servers are.
import { env } from "rt:config";

import { events } from "./events.ts";
import { leaves, policies, proxies, tunnels } from "./requests.ts";
import { endings, parts, waits } from "./sockets.ts";

async function run(part: string): Promise<void> {
  switch (part) {
    case "proxies":
      return await proxies();
    case "tunnels":
      return await tunnels();
    case "policies":
      return await policies();
    case "leaves":
      return await leaves();
    case "parts":
      return await parts();
    case "endings":
      return await endings();
    case "waits":
      return await waits();
    case "events":
      return await events();
    default:
      throw new RangeError(`no part is called ${part}`);
  }
}

await run(env.require("PART"));
