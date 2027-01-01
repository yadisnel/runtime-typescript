// `ws.publish`: the topics of a core, and the channel that takes a message to all of them.
import type { Bytes } from "../bytes/bytes.ts";
import type { ChannelBackend } from "../core/backend.ts";
import { type BroadcastChannel, channel } from "../core/channel.ts";

/** What `ws.publish` sends, as it goes to other processes. */
export interface TopicMessage {
  topic: string;
  data: string | Bytes;
}

/** Gives a message to one WebSocket. It never throws. */
type Taker = (data: string | Bytes) => void;

const NAME = "rt:ws";

/** Who gets the messages of each topic on this core. A topic of nobody is not here. */
const topics: Map<string, Set<Taker>> = new Map();
let opened: BroadcastChannel<TopicMessage> | undefined;
let isListening = false;

function shared(): BroadcastChannel<TopicMessage> {
  opened ??= channel<TopicMessage>(NAME);
  return opened;
}

function deliver({ topic, data }: TopicMessage): void {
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
 * Takes the messages of `ws.publish` to every process that uses the same server, and theirs to this one. A program calls it
 * once when it starts, before the first topic.
 * @throws {TypeError} With the code `ERR_CHANNEL_TYPE`, when the topics are already in use.
 * @example
 * ```ts
 * import { redis } from "rt:redis";
 * function start(server: string): void {
 *   ws.share(redis.channels(redis.connect(server)));
 * }
 * ```
 */
export function share(backend: ChannelBackend<TopicMessage>): void {
  opened = channel<TopicMessage>(NAME, { backend });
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
