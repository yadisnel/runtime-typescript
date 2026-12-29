// `MessageEvent` and `CloseEvent` (035 FR-006): what `WebSocket` and `EventSource` give to their listeners.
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
}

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
}
