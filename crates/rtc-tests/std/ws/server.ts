// `ws.upgrade` (035 FR-001, FR-002): the answers to the handshakes. The messages need a server: `e2e/programs/sockets`.
import { Ctx, HttpError } from "rt:http";
import { Duration } from "rt:time";
import { type ServerSocket, ws } from "rt:ws";

interface Player {
  name: string;
}

const HANDSHAKE: [string, string][] = [
  ["upgrade", "websocket"],
  ["connection", "keep-alive, Upgrade"],
  ["sec-websocket-version", "13"],
  ["sec-websocket-key", "dGhlIHNhbXBsZSBub25jZQ=="],
  ["sec-websocket-protocol", "other, chat"],
  ["sec-websocket-extensions", "permessage-deflate"],
];
const lines: string[] = [];

/** The handshake with `value` in the header `name`, or without it. */
function changed(name: string, value: string | undefined): Headers {
  const headers = new Headers(HANDSHAKE);
  if (value === undefined) {
    headers.delete(name);
  } else {
    headers.set(name, value);
  }
  return headers;
}

function play(ctx: Ctx, origins: string[]): Response {
  return ws.upgrade<Player>(
    ctx,
    {
      open: (s) => {
        s.data = { name: "ana" };
        s.subscribe("players");
      },
      message: async (s, data) => {
        s.send(typeof data === "string" ? `${s.data.name}: ${data}` : data);
        await ws.publish("players", data);
      },
      close: (s, code, reason) => lines.push(`${s.data.name} ${code} ${reason}`),
      error: (_, error) => lines.push(error.message),
    },
    {
      protocols: ["chat"],
      compress: true,
      origins,
      idleTimeout: Duration.minutes(1),
      data: { name: "nobody" },
    },
  );
}

function shown(name: string, headers: Headers, origins: string[] = []): string {
  const ctx = Ctx.of(new Request("https://a.example/play", { headers }), {});
  try {
    const answer = play(ctx, origins);
    return `${name}: ${answer.status} ${JSON.stringify([...answer.headers])} ${answer.body === null}`;
  } catch (error) {
    return error instanceof HttpError
      ? `${name}: ${error.status} ${error.message} ${JSON.stringify([...error.headers])}`
      : `${name}: another error`;
  }
}

/** A program that reads the messages in a loop, which has no server here. */
async function echo(s: ServerSocket): Promise<void> {
  for await (const message of s.messages()) {
    s.send(message);
  }
}

function withLoop(): number {
  const ctx = Ctx.of(new Request("https://a.example/echo", { headers: HANDSHAKE }), {});
  const loops: Promise<void>[] = [];
  return ws.upgrade(ctx, { open: (s) => loops.push(echo(s)) }).status;
}

export async function run(): Promise<string> {
  await ws.publish("players", "nobody hears it");
  return [
    shown("right", new Headers(HANDSHAKE)),
    shown("own page", changed("origin", "http://a.example")),
    shown("another page", changed("origin", "https://b.example")),
    shown("allowed page", changed("origin", "https://b.example"), ["https://b.example"]),
    shown("any page", changed("origin", "null"), ["*"]),
    shown("a page", changed("upgrade", undefined)),
    shown("another version", changed("sec-websocket-version", "8")),
    shown("a wrong key", changed("sec-websocket-key", "x")),
    shown("no protocol", changed("sec-websocket-protocol", undefined)),
    `loop: ${withLoop()}`,
    ...lines,
  ].join("\n");
}
