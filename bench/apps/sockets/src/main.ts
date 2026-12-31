// Opens SOCKETS WebSockets to SERVER, from every core, and says `ready`. After IDLE_SECONDS one of them sends messages that
// the server gives to all of them. It writes the median of the milliseconds from each message until the last one has it.
import { env } from "rt:config";
import { coreCount, coreId, mapCores } from "rt:core";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";
import { type ClientSocket, ws } from "rt:ws";

const MESSAGES = 21;
const STEP = Duration.millis(1);

const server = env.require("SERVER");
const total = Number(env.require("SOCKETS"));
const idle = Duration.parse(`${env.require("IDLE_SECONDS")}s`);

/** The WebSockets of this core and what they got. */
const sockets: ClientSocket[] = [];
const loops: Promise<void>[] = [];
let arrived = 0;
let last = 0;

async function listen(socket: ClientSocket): Promise<void> {
  for await (const _ of socket) {
    arrived += 1;
    last = performance.now();
  }
}

/** Opens the part of the WebSockets that this core has. */
async function join(): Promise<void> {
  const own = Math.floor(total / coreCount()) + (coreId() < total % coreCount() ? 1 : 0);
  while (sockets.length < own) {
    const socket = await ws.connect(server, { compress: false });
    sockets.push(socket);
    loops.push(listen(socket));
  }
}

async function leave(): Promise<void> {
  await Promise.all(sockets.map((socket) => socket.close()));
  await Promise.all(loops);
}

function sum(counts: number[]): number {
  return counts.reduce((all, count) => all + count, 0);
}

/** The milliseconds from a message until the last WebSocket has it. The clock is one for the whole process. */
async function message(): Promise<number> {
  await mapCores(() => {
    arrived = 0;
  });
  const begin = performance.now();
  await sockets[0]?.send("news");
  while (sum(await mapCores(() => arrived)) < total) {
    await sleep(STEP);
  }
  return Math.max(...await mapCores(() => last)) - begin;
}

/** The modules run on every core, and only the first one gives the orders. */
if (coreId() === 0) {
  await mapCores(join);
  console.log("ready");
  await sleep(idle);
  const times: number[] = [];
  while (times.length < MESSAGES) {
    times.push(await message());
  }
  await mapCores(leave);
  console.log(`${times.sort((a, b) => a - b)[Math.floor(MESSAGES / 2)]}`);
}
