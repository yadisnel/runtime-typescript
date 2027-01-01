// Both sides of a WebSocket for the test suite of Autobahn: `/echo` gives back each message, and
// `/cases?server=` answers what the suite at an address says of each of its cases with the client.
import type { Ctx } from "rt:http";
import { json } from "rt:json";
import { log } from "rt:log";
import { ws } from "rt:ws";

/** The largest message of the suite, which waits for its client whole. */
const LARGEST: i64 = 16_777_216;
const AGENT = "agent=rt";

function echo(ctx: Ctx): Response {
  return ws.upgrade(
    ctx,
    { message: (s, data) => s.send(data) },
    { maxMessage: LARGEST, maxBuffered: 4 * LARGEST, compress: true },
  );
}

/** The first message of the WebSocket at `url`, empty when it ends without one. */
async function told(url: string): Promise<string> {
  const socket = await ws.connect(url);
  for await (const message of socket) {
    await socket.close();
    return typeof message === "string" ? message : message.toText();
  }
  return "";
}

/** Gives the suite each of its messages back, until it ends the WebSocket. */
async function answer(url: string): Promise<void> {
  try {
    const socket = await ws.connect(url, { maxMessage: LARGEST });
    for await (const message of socket) {
      await socket.send(message);
    }
  } catch (error) {
    // Many cases break the protocol on purpose: the suite says whether the client did right.
    log.debug("the case ended", { error });
  }
}

/** A line for each case: its number in the suite and what the suite says of it. */
async function* cases(server: string): AsyncGenerator<string> {
  const count = Number(await told(`${server}/getCaseCount`));
  for (let at = 1; at <= count; at += 1) {
    const which = `case=${at}&${AGENT}`;
    await answer(`${server}/runCase?${which}`);
    const [info, status] = [
      await told(`${server}/getCaseInfo?${which}`),
      await told(`${server}/getCaseStatus?${which}`),
    ];
    const { id } = json.parse<{ id: string }>(info);
    const { behavior } = json.parse<{ behavior: string }>(status);
    yield `${id} ${behavior}\n`;
  }
}

export default {
  fetch(_request: Request, ctx: Ctx): Response {
    return ctx.url.pathname === "/echo"
      ? echo(ctx)
      : ctx.stream(cases(ctx.url.searchParams.get("server") ?? ""));
  },
};
