// The topics of the WebSockets of processes that share a server of Redis or of NATS.
import { Bytes } from "rt:bytes";
import { env } from "rt:config";
import type { Ctx } from "rt:http";
import { nats } from "rt:nats";
import { redis } from "rt:redis";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";
import { ws } from "rt:ws";

const ROOM = "room";
const JOINED = "joined";
const TEXT = "ñ";

/** Shares the topics through the server of a process that the test starts with one. */
export async function share(): Promise<void> {
  const server = env.get("TOPICS_SERVER");
  if (server === undefined) {
    return;
  }
  ws.share(
    server.startsWith("redis:")
      ? redis.channels(redis.connect(server))
      : nats.channels(await nats.connect(server)),
  );
}

/** A WebSocket that gets what anybody publishes in the room. */
export function join(ctx: Ctx): Response {
  return ws.upgrade(ctx, {
    open: (socket) => {
      socket.subscribe(ROOM);
      socket.send(JOINED);
    },
  });
}

/** Fills `heard` with what a WebSocket of the process at `peer` gets, each message once, until some bytes. */
async function listen(peer: string, heard: string[]): Promise<void> {
  await using socket = await ws.connect(`ws://${peer}/join`);
  for await (const message of socket) {
    if (typeof message !== "string") {
      heard.push(message.toHex());
      return;
    }
    if (!heard.includes(message)) {
      heard.push(message);
    }
  }
}

/** Publishes a text until each of the other processes listens to the server, and then some bytes. */
export async function shared(): Promise<string[]> {
  const readers = env
    .require("TOPICS_PEERS")
    .split(",")
    .map((peer) => ({ peer, heard: new Array<string>() }));
  const reading = Promise.all(readers.map(async ({ peer, heard }) => await listen(peer, heard)));
  while (!readers.every(({ heard }) => heard.includes(TEXT))) {
    await ws.publish(ROOM, TEXT);
    await sleep(Duration.millis(20));
  }
  await ws.publish(ROOM, Bytes.from([0, 255]));
  await reading;
  return readers.map(({ heard }) => heard.join(" "));
}
