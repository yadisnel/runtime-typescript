// `MessageEvent` and `CloseEvent`: what `WebSocket` and `EventSource` give to their listeners.
import { Event, type EventInit } from "./events.ts";

interface MessageEventInit<T> extends EventInit {
  data?: T;
  lastEventId?: string;
  origin?: string;
}

interface CloseEventInit extends EventInit {
  code?: number;
  reason?: string;
  wasClean?: boolean;
}

/**
 * A message that came by a WebSocket or by server-sent events.
 * @example
 * ```ts
 * const event = new MessageEvent("message", { data: "hello" });
 * console.log(event.data); // hello
 * ```
 */
export class MessageEvent<T = unknown> extends Event {
  readonly data: T | null;
  readonly lastEventId: string;
  readonly origin: string;

  constructor(type: string, eventInitDict?: MessageEventInit<T>) {
    super(type, eventInitDict);
    this.data = eventInitDict?.data ?? null;
    this.lastEventId = eventInitDict?.lastEventId ?? "";
    this.origin = eventInitDict?.origin ?? "";
  }

  override get [Symbol.toStringTag](): string {
    return "MessageEvent";
  }
}

/**
 * The end of a WebSocket, with its code and its reason.
 * @example
 * ```ts
 * const event = new CloseEvent("close", { code: 1000, reason: "done", wasClean: true });
 * console.log(event.code); // 1000
 * ```
 */
export class CloseEvent extends Event {
  readonly code: number;
  readonly reason: string;
  readonly wasClean: boolean;

  constructor(type: string, eventInitDict?: CloseEventInit) {
    super(type, eventInitDict);
    this.code = eventInitDict?.code ?? 0;
    this.reason = eventInitDict?.reason ?? "";
    this.wasClean = eventInitDict?.wasClean ?? false;
  }

  override get [Symbol.toStringTag](): string {
    return "CloseEvent";
  }
}
