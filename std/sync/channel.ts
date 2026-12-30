import { checkCount } from "../collections/structures/bounds.ts";
import { Deque } from "../collections/structures/deque.ts";
import { channelClosed } from "./errors.ts";
import { Line } from "./line.ts";
import { retyped, wrapped } from "./native.ts";

/** What a channel gives: a value, or its end. */
interface Received<T> {
  readonly isEnd: boolean;
  readonly value: T | undefined;
}

/** A `send` that waits for a place. */
interface Sender<T> {
  readonly value: T;
  readonly sent: () => void;
  readonly refused: (error: Error) => void;
}

/**
 * A queue between tasks of one core: some send values and others receive them in order.
 * @example
 * ```ts
 * const jobs = new Channel<string>(2);
 * await jobs.send("first");
 * await jobs.send("second");
 * jobs.close();
 * for await (const job of jobs) {
 *   console.log(job);
 * }
 * ```
 */
export class Channel<T> {
  private readonly capacity: i64;
  private readonly values: Deque<T> = new Deque<T>();
  /** There are senders only when the channel is full, and receivers only when it is empty. */
  private readonly senders: Line<Sender<T>> = new Line<Sender<T>>();
  private readonly receivers: Line<(received: Received<T>) => void> = new Line<
    (received: Received<T>) => void
  >();
  private isClosed = false;

  constructor(capacity: i32 = 0) {
    checkCount(capacity);
    this.capacity = capacity;
  }

  get closed(): boolean {
    return this.isClosed;
  }

  get length(): i32 {
    return wrapped<i64, i32>(this.values.length);
  }

  async send(v: T): Promise<void> {
    if (this.isClosed) {
      throw channelClosed();
    }
    if (this.trySend(v)) {
      return;
    }
    const { promise, resolve, reject } = Promise.withResolvers<void>();
    this.senders.add({ value: v, sent: () => resolve(), refused: reject });
    await promise;
  }

  trySend(v: T): boolean {
    if (this.isClosed) {
      return false;
    }
    const receive = this.receivers.take();
    if (receive !== undefined) {
      receive({ isEnd: false, value: v });
      return true;
    }
    if (this.values.length >= this.capacity) {
      return false;
    }
    this.values.pushBack(v);
    return true;
  }

  async recv(): Promise<T | undefined> {
    const received = await this.next();
    return received.value;
  }

  tryRecv(): T | undefined {
    return this.ready()?.value;
  }

  close(): void {
    if (this.isClosed) {
      return;
    }
    this.isClosed = true;
    for (let sender = this.senders.take(); sender !== undefined; sender = this.senders.take()) {
      sender.refused(channelClosed());
    }
    for (
      let receive = this.receivers.take();
      receive !== undefined;
      receive = this.receivers.take()
    ) {
      receive({ isEnd: true, value: undefined });
    }
  }

  async *[Symbol.asyncIterator](): AsyncGenerator<T, void, undefined> {
    for (let received = await this.next(); !received.isEnd; received = await this.next()) {
      yield retyped(received.value);
    }
  }

  /** What a `recv` gives without waiting, or `undefined` when it has to wait. */
  private ready(): Received<T> | undefined {
    const isBuffered = this.values.length > 0;
    const sender = this.senders.take();
    if (sender !== undefined) {
      sender.sent();
      if (!isBuffered) {
        return { isEnd: false, value: sender.value };
      }
      this.values.pushBack(sender.value);
    }
    if (isBuffered) {
      return { isEnd: false, value: this.values.popFront() };
    }
    return this.isClosed ? { isEnd: true, value: undefined } : undefined;
  }

  private next(): Promise<Received<T>> {
    const received = this.ready();
    if (received !== undefined) {
      return Promise.resolve(received);
    }
    const { promise, resolve } = Promise.withResolvers<Received<T>>();
    this.receivers.add(resolve);
    return promise;
  }
}
