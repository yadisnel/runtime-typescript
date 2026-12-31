// The WebSockets and the events of a server. `/notes` gives what the sockets noted on the core of the connection.
import type { Ctx } from "rt:http";
import { sse, type SseEvent } from "rt:sse";
import { Duration } from "rt:time";
import { type ServerSocket, ws } from "rt:ws";

interface Visitor {
  name: string;
  messages: i32;
}

const TOPIC = "chat";

function after(millis: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, millis));
}

function echo(ctx: Ctx): Response {
  return ws.upgrade<Visitor>(
    ctx,
    {
      open: (s) => {
        s.data.name = s.protocol;
        s.send(`hello ${s.data.name}`);
      },
      message: async (s, data) => {
        // Two messages that come together are still answered in their order.
        await after(data === "slow" ? 100 : 0);
        s.data.messages += 1;
        if (data === "leave") {
          s.close(3001, `after ${s.data.messages}`);
        } else if (data === "fail") {
          throw new Error("the handler failed");
        } else {
          s.send(data);
        }
      },
      close: (s, code, reason) => console.error(`closed ${s.data.name} ${code} ${reason}`),
    },
    { protocols: ["a", "b"], maxMessage: 1000, compress: true, data: { name: "", messages: 0 } },
  );
}

/** Never waits, so that a client that does not read fills what may wait for it. */
function flood(ctx: Ctx): Response {
  return ws.upgrade(ctx, {
    message: (s) => {
      let most: i64 = 0;
      for (let count = 0; count < 2000; count += 1) {
        s.send("x".repeat(100_000));
        // The system takes some while the loop runs, so the end is no place to look at it.
        const waiting = s.bufferedAmount;
        most = waiting > most ? waiting : most;
      }
      console.error(`flooded ${most > 0}`);
    },
    close: (_, code) => console.error(`flood ${code}`),
  });
}

async function answerAll(s: ServerSocket): Promise<void> {
  for await (const message of s.messages()) {
    s.send(typeof message === "string" ? message.toUpperCase() : message);
  }
  console.error("the loop ended");
}

function loop(ctx: Ctx): Response {
  return ws.upgrade(ctx, { open: (s) => ctx.waitUntil(answerAll(s)) });
}

function chat(ctx: Ctx): Response {
  return ws.upgrade(ctx, {
    open: (s) => {
      s.subscribe(TOPIC);
      s.send("joined");
    },
    message: async (s, data) => {
      if (data === "leave the topic") {
        s.unsubscribe(TOPIC);
        s.send("left");
      } else {
        await ws.publish(TOPIC, data);
      }
    },
  });
}

async function* ticks(): AsyncGenerator<i32> {
  try {
    yield 1;
    await after(60_000);
    yield 2;
  } finally {
    console.error("the source ended");
  }
}

/** Two numbers after `last`; then it waits, when it `holds` its first client. */
async function* numbers(last: number, holds: boolean): AsyncGenerator<SseEvent<number>> {
  for (const data of [last + 1, last + 2]) {
    yield { data, id: `${data}` };
  }
  if (holds && last === 0) {
    await after(60_000);
  }
}

/** Goes on after the event that the client had last, up to 4. */
function counted(ctx: Ctx): Response {
  const last = Number(ctx.headers.get("last-event-id") ?? 0);
  if (last >= 4) {
    return new Response(null, { status: 204 });
  }
  return sse(ctx, numbers(last, ctx.url.searchParams.has("hold")), { retry: Duration.millis(10) });
}

let open: () => void = () => {};
const gate = new Promise<void>((resolve) => {
  open = resolve;
});

/** Handles no message until somebody asks for `/open`, and then says how many came before `count`. */
function slow(ctx: Ctx): Response {
  let messages = 0;
  return ws.upgrade(ctx, {
    message: async (s, data) => {
      await gate;
      if (data === "count") {
        s.send(`${messages}`);
      }
      messages += 1;
    },
  });
}

export default {
  fetch(_request: Request, ctx: Ctx): Response {
    switch (ctx.url.pathname) {
      case "/numbers":
        return counted(ctx);
      case "/slow":
        return slow(ctx);
      case "/open":
        open();
        return ctx.text("open");
      case "/echo":
        return echo(ctx);
      case "/flood":
        return flood(ctx);
      case "/loop":
        return loop(ctx);
      case "/chat":
        return chat(ctx);
      case "/events":
        return sse(ctx, ticks(), { retry: Duration.millis(10) });
      default:
        return ctx.text("here");
    }
  },
};
