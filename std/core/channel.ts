import { declared } from "../metrics/registry.ts";
import { Notify } from "../sync/notify.ts";
import { channelClosed, otherType } from "./errors.ts";
import { coreKind, detached, retyped } from "./native.ts";
import type { Sendable } from "./sendable.ts";
import { mapCores } from "./smp.ts";

/** How many messages a reader of `messages()` may leave unread before it loses the oldest one. */
const CAPACITY: i32 = 1024;

/** `rt_channel_dropped_total` (053 `contracts/builtin-metrics.md`). */
const lost = declared({
  name: "rt_channel_dropped_total",
  help: "Messages of channels that a slow reader lost",
  kind: "counter",
  labels: [],
  aggregate: "sum",
  buckets: [],
}).of(undefined);

interface ChannelOptions {
  /** Where the messages go: `"local"`, every core of this process. */
  backend?: "local";
  /** How many messages wait for each reader of `messages()` on a core. It is 1024 if you say nothing. */
  capacity?: i32;
}

/** Who gets the messages of a channel on one core. */
class Room<T> {
  readonly takers: Set<(message: T) => void> = new Set();
  constructor(readonly kind: i32) {}
}

/** The rooms of this core, by the name of their channel. */
const rooms: Map<string, Room<unknown>> = new Map();

/** The room of the channel `name` on this core. Two channels with one name have messages of one type. */
function roomOf<T>(name: string): Room<T> {
  const kind = coreKind<T>([]);
  const known = rooms.get(name);
  if (known === undefined) {
    const made = new Room<T>(kind);
    rooms.set(name, retyped<Room<T>, Room<unknown>>(made));
    return made;
  }
  if (known.kind !== kind) {
    throw otherType(name);
  }
  return retyped<Room<unknown>, Room<T>>(known);
}

/** What stops a handler from getting more messages. */
export class Subscription {
  private readonly leave: () => void;

  /** @internal */
  constructor(leave: () => void) {
    this.leave = leave;
  }

  unsubscribe(): void {
    this.leave();
  }
}

/** A channel whose messages reach every core of the process. */
export class BroadcastChannel<T> {
  private readonly name: string;
  private readonly capacity: i32;
  private readonly room: Room<T>;
  /** What this channel has open on this core. */
  private readonly own: Set<() => void> = new Set();
  private isClosed: boolean = false;

  private constructor(name: string, capacity: i32) {
    this.name = name;
    this.capacity = capacity;
    this.room = roomOf<T>(name);
  }

  /** @internal */
  static open$<T>(name: string, capacity: i32): BroadcastChannel<T> {
    return new BroadcastChannel<T>(name, capacity);
  }

  /** Gives a copy of `message` to the subscribers of every core, this one included, and waits until they have it. */
  async publish(message: T): Promise<void> {
    this.check();
    const name = this.name;
    // The sender may change its message when this returns.
    const copy = structuredClone(message);
    await mapCores(() => deliver(name, copy));
  }

  /** Calls `handler` on this core with each message from now on. */
  subscribe(handler: (message: T) => void | Promise<void>): Subscription {
    this.check();
    const taker = (message: T): void => {
      detached(handled(handler, message));
    };
    const leave = (): void => {
      this.room.takers.delete(taker);
      this.own.delete(leave);
    };
    this.room.takers.add(taker);
    this.own.add(leave);
    return new Subscription(leave);
  }

  /** The messages from now on, until the channel closes. */
  messages(): AsyncIterable<T> {
    this.check();
    const waiting: T[] = [];
    const arrived = new Notify();
    let isOpen = true;
    const taker = (message: T): void => {
      if (waiting.length >= this.capacity) {
        waiting.shift();
        lost.total += 1;
      }
      waiting.push(message);
      arrived.notifyOne();
    };
    const leave = (): void => {
      isOpen = false;
      this.room.takers.delete(taker);
      this.own.delete(leave);
      arrived.notifyOne();
    };
    this.room.takers.add(taker);
    this.own.add(leave);
    return read(waiting, arrived, () => isOpen, leave);
  }

  /** Ends the subscriptions and the loops of this channel on this core. Another call does nothing. */
  close(): void {
    this.isClosed = true;
    for (const leave of [...this.own]) {
      leave();
    }
  }

  private check(): void {
    if (this.isClosed) {
      throw channelClosed(this.name);
    }
  }
}

async function* read<T>(
  waiting: T[],
  arrived: Notify,
  isOpen: () => boolean,
  leave: () => void,
): AsyncGenerator<T, void> {
  try {
    for (;;) {
      while (waiting.length > 0) {
        yield waiting.shift() as T;
      }
      if (!isOpen()) {
        return;
      }
      await arrived.wait();
    }
  } finally {
    leave();
  }
}

/** The promise of a handler that fails is an unhandled rejection, as that of any function nobody waits for. */
async function handled<T>(handler: (message: T) => void | Promise<void>, message: T): Promise<
  void
> {
  await handler(message);
}

/** Gives `message` to those who take the messages of the channel `name` on this core. */
function deliver<T>(name: string, message: T): void {
  for (const taker of [...roomOf<T>(name).takers]) {
    taker(message);
  }
}

/** The channel `name`, whose messages reach every core of the process. */
export function channel<T extends Sendable>(
  name: string,
  options?: ChannelOptions,
): BroadcastChannel<T> {
  const capacity = options?.capacity ?? CAPACITY;
  if (capacity < 1) {
    const error = new RangeError(`A channel cannot keep ${capacity} messages`);
    error.code = "ERR_OUT_OF_RANGE";
    throw error;
  }
  return BroadcastChannel.open$<T>(name, capacity);
}
