import { type Ctx, httpClient } from "rt:http";
import { NetError } from "rt:net";
import { Duration } from "rt:time";

import { EVERY } from "../ticks.ts";

/** What a client gets of `/ticks` when its time ends between two of them. */
export async function GET(ctx: Ctx): Promise<Response> {
  const client = httpClient({ allowPrivate: true, proxy: null, baseUrl: ctx.url.origin });
  const response = await client.get("/ticks", { timeout: Duration.millis(2.5 * EVERY) });
  const decoder = new TextDecoder();
  let text = String(response.status);
  try {
    for await (const chunk of response.body ?? []) {
      text += ` ${decoder.decode(chunk).trim()}`;
    }
  } catch (error) {
    text += ` ${error instanceof NetError ? error.code : String(error)}`;
  }
  return ctx.text(`${text} ${client.stats().open}`);
}
