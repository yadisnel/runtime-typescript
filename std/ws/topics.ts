// `ws.publish` (035 FR-004): the topics of a core, and the channel that takes a message to all of them.
import type { Bytes } from "../bytes/bytes.ts";
import { type BroadcastChannel, channel } from "../core/channel.ts";

interface Published {
  topic: string;
  data: string | Bytes;
}

/** Gives a message to one WebSocket. It never throws. */
type Taker = (data: string | Bytes) => void;

const NAME = "rt:ws";

/** Who gets the messages of each topic on this core. A topic of nobody is not here. */
const topics: Map<string, Set<Taker>> = new Map();
let opened: BroadcastChannel<Published> | undefined;
let isListening = false;

function shared(): BroadcastChannel<Published> {
  opened ??= channel<Published>(NAME);
  return opened;
}

function deliver({ topic, data }: Published): void {
  for (const take of topics.get(topic) ?? []) {
    take(data);
  }
}

export function join(topic: string, take: Taker): void {
  if (!isListening) {
    isListening = true;
    shared().subscribe(deliver);
  }
  const takers = topics.get(topic);
  if (takers === undefined) {
    topics.set(topic, new Set([take]));
  } else {
    takers.add(take);
  }
}

export function leave(topic: string, take: Taker): void {
  const takers = topics.get(topic);
  takers?.delete(take);
  if (takers?.size === 0) {
    topics.delete(topic);
  }
}

/**
 * Sends a message to the WebSockets of every core that are subscribed to `topic`. Settled when all the cores have it.
 * @example
 * ```ts
 * await ws.publish("room", "hello");
 * ```
 */
export function publish(topic: string, data: string | Bytes): Promise<void> {
  return shared().publish({ topic, data });
}
