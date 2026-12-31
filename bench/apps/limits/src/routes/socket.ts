// Gives what one WebSocket says to all of them.
import type { Ctx } from "rt:http";
import { ws } from "rt:ws";

const NEWS = "news";

export function GET(ctx: Ctx): Response {
  return ws.upgrade(ctx, {
    open: (s) => s.subscribe(NEWS),
    message: async (_, data) => await ws.publish(NEWS, data),
  });
}
